//! Inventaire vu par l'agent (ticket 5.10, tâche 4a).
//!
//! L'extension rend, par `project.inventory`, des faits bruts de QGIS : SCR en code explicite,
//! type de champ nommé par le fournisseur, nom WKB de la géométrie. Le modèle ajusté, lui, a
//! appris sur des inventaires d'une autre forme, celle du générateur de `training/` :
//!
//! ```json
//! {"project": {"name": "...", "epsg": 2154, "utm_epsg": 32631},
//!  "layers": [{"layer_id": "...", "name": "...", "kind": "vector", "geometry": "MultiPolygon",
//!              "epsg": 2154, "feature_count": 120, "source": "plu.gpkg",
//!              "fields": [{"name": "typezone", "type": "string", "values": ["N", "U"]}]}],
//!  "unloaded_files": [{"path": "donnees/cantons.gpkg", "kind": "vector"}]}
//! ```
//!
//! La traduction vit ici, dans le noyau, pour que l'extension garde un contrat stable de faits
//! QGIS et que cette forme, qui bouge avec un ré-entraînement, soit confrontée au générateur
//! par un test (`training/tests/forme_inventaire.rs`). Une clé brute absente (extension
//! antérieure) donne une clé absente, jamais une erreur.
//!
//! **Budget d'inventaire** (ticket 5.18). Chaque plan exécuté ajoute ses couches de résultat au
//! projet, donc à l'inventaire lu par le modèle : enchaînées dans une session, les phrases finissent
//! par ne plus tenir dans le contexte. `within_budget_by_batches` borne l'inventaire vu par le
//! modèle : toutes les couches de l'utilisateur, et des couches de résultat les plus récentes ;
//! au dépassement du budget, les plus anciennes sortent par paquets (ticket 5.19). Rien n'est
//! retiré de QGIS, et la forme d'une couche gardée ne change pas.
//!
//! **Ordre stable et identifiants courts** (ticket 5.19). La lecture de l'inventaire domine la
//! durée d'une phrase quand il change ; le moteur reprend un instantané pris à une frontière de couches
//! si tout ce qui la précède est inchangé. `stable_order` range donc les couches de l'utilisateur
//! d'abord (dans l'ordre de QGIS), puis les résultats du plus ancien au plus récent : un plan
//! exécuté n'ajoute ses couches qu'à la fin. L'entraînement mélange l'ordre des couches, cet ordre
//! est donc un ordre déjà vu. `ShortIds` montre au modèle un identifiant court `nom_<4 hex>`
//! (forme apprise) pour un identifiant QGIS `nom_<uuid>`, que le modèle recopie bien plus vite ;
//! le noyau retraduit le plan rendu avant de le vérifier et de le garder : le journal, le plan
//! gardé et l'extension ne voient que les vrais identifiants.
//!
//! **Résultats allégés** (ticket 5.22). Une couche de résultat coûte cher à relire : un plan de
//! démo en produit quatre, et une sélection porte tous les champs de sa couche, valeurs comprises.
//! `without_intermediates` retire de la vue les sorties qu'une étape exécutée du même plan a
//! consommées, reconnues par leur fichier source (le noyau les déduit du journal du projet, ticket
//! 5.34 : elles restent cachées après une relance ou un rejeu, sous de nouveaux ids), et
//! `results_without_values` ôte la clé `values` des champs des résultats. Les couches de
//! l'utilisateur ne changent pas ; QGIS, le journal et le plan gardé non plus.
//!
//! **Vue triée d'un gros projet** (ticket 5.46, changement de cap du 2026-11-10). Le budget ne
//! retire que des résultats : un projet d'une soixantaine de couches de l'utilisateur ne tient
//! jamais. `sorted_view` garde la vue de `model_inventory` tant que les couches de l'utilisateur
//! tiennent sous un seuil ; au-dessus, elle rend un `index` réduit (`{layer_id, name,
//! geometry}`) de toutes les couches, stable d'une demande à l'autre pour un même état du
//! projet, et dans `layers` le détail
//! des couches que la demande désigne, puis des résultats et des couches cités par le dernier
//! plan exécuté, puis des rasters, jusqu'au budget de la vue triée. Elle est le seul chemin de
//! composition (ticket 5.48) : `plan.propose`, `cassini plan` et les mesures de `ai/tests` lui
//! passent la demande ; le noyau y ajoute le dernier plan lu dans le journal, et, pour une
//! redemande élargie, les couches à détailler en plus. L'IA externe, elle, lit `project.inventory`
//! brut (AD-29).
//!
//! **Fichiers à côté du projet** (bug 11, 2026-12-03). `agent_inventory` rend `unloaded_files`
//! vide : l'extension ne parcourt pas le disque. Le noyau, lui, liste en lecture seule et de façon
//! bornée les fichiers de données du dossier du projet (`data_files`), et `with_unloaded_files` en
//! montre au plus `MAX_UNLOADED_FILES` au modèle, chemins relatifs au projet, avant la vue triée :
//! ils comptent donc dans les budgets de la vue. `project.inventory` brut et le journal n'en
//! portent rien.

mod project_files;
mod sorted_view;

pub use project_files::{
    data_files, declared_data_files, with_unloaded_files, DataFile, MAX_DEPTH, MAX_ENTRIES_READ,
    MAX_PATH_CHARS, MAX_UNLOADED_FILES,
};

pub use sorted_view::{
    sorted_view, sorted_view_learned, LastPlan, ViewLimits, DETAIL_MAX_CHARS, DETAIL_MAX_FIELDS,
    INDEX_BUDGET_CHARS, INDEX_LOW_CHARS, SORTED_BUDGET_CHARS, SORT_THRESHOLD_CHARS,
};

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::time::SystemTime;

use serde_json::{json, Map, Value};

/// Plafond de valeurs d'un champ texte : le jeu tenu à l'écart en montre 10 au plus,
/// l'entraînement 9. Au-delà, le champ n'a pas de clé `values`.
pub const MAX_VALUES: usize = 10;

/// Budget de l'inventaire vu par le modèle, en caractères de son texte JSON compact (celui que
/// le prompt court recopie). Mesuré le 2026-10-24 avec le tokeniseur du modèle livré
/// (`docs/entrainement-du-modele.md`, « Budget d'inventaire ») : l'inventaire de Villeneuve
/// compte 0,364 jeton par caractère, une couche d'intersection à 34 champs 0,362. Au budget, la
/// redemande au pire cas (sortie recopiée à son plafond, huit écarts, longue phrase) laisse
/// encore les 1 024 jetons de la réponse dans les 8 192 du contexte, avec une marge. Le noyau
/// ne tokenise pas (il ne dépend pas de l'IA) : le contrôle exact de `cassini-ai` reste le
/// dernier filet, et le test `the_inventory_budget_fits_the_context_with_the_real_tokenizer`
/// le vérifie au pire cas.
pub const INVENTORY_BUDGET_CHARS: usize = 14_000;

/// Seuil bas du retrait par paquets (ticket 5.19, décision du 2026-10-29) : quand l'inventaire vu
/// dépasse `INVENTORY_BUDGET_CHARS`, les résultats les plus anciens sortent jusqu'à descendre sous
/// ce seuil, la moitié du budget. La phrase du retrait relit les résultats gardés ; les suivantes
/// n'ajoutent que leurs couches, jusqu'au prochain dépassement.
pub const INVENTORY_LOW_CHARS: usize = 7_000;

/// Un fichier du dossier de travail Cassini du projet (`<projet>.cassini/`, ou de ses dossiers
/// de rejeu `replay/` et `replay-<n>/`) et sa date de
/// modification : une couche dont la source porte ce nom est une couche de résultat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkFile {
    /// Nom du fichier, sans dossier (le dernier segment de `source` dans l'inventaire).
    pub name: String,
    pub modified: SystemTime,
}

/// Nombre de caractères du texte JSON compact de `value`.
fn json_chars(value: &Value) -> usize {
    value.to_string().chars().count()
}

/// L'inventaire traduit, borné par paquets (ticket 5.19) : sous `budget` caractères pour le modèle,
/// en retirant les résultats les plus anciens jusqu'à `low` à chaque dépassement.
///
/// Le noyau ne garde rien d'une phrase à l'autre : la décision est rejouée sur les résultats
/// présents, du plus ancien au plus récent (même ordre que `stable_order`). Chaque résultat est
/// ajouté à la vue ; si elle dépasse alors `budget`, les plus anciens de la vue en sortent jusqu'à
/// ce qu'elle tienne sous `low`, sauf le résultat qui vient d'entrer : il ne sort que s'il ne tient
/// pas sous `budget` à côté des couches de l'utilisateur. Un résultat plus récent ne fait que
/// prolonger ce rejeu : tant que la vue ne redépasse pas le budget, les résultats gardés restent
/// les mêmes, et l'invite d'avant reste un préfixe de la nouvelle. Les couches de l'utilisateur ne sortent jamais (si elles seules
/// dépassent, le contrôle du contexte de l'IA tranche). Ordre d'entrée gardé, couches gardées
/// intactes.
pub fn within_budget_by_batches(
    inventory: Value,
    work_files: &[WorkFile],
    budget: usize,
    low: usize,
) -> Value {
    let Some(layers) = inventory.get("layers").and_then(Value::as_array) else {
        return inventory;
    };
    // Taille de la vue : l'inventaire sans couche, plus chaque couche et une virgule entre deux.
    let mut empty = inventory.clone();
    empty["layers"] = json!([]);
    let sizes: Vec<usize> = layers.iter().map(json_chars).collect();
    let keep = kept_by_batches(
        json_chars(&empty),
        &sizes,
        &results_oldest_first(layers, work_files),
        budget,
        low,
    );
    let mut out = inventory.clone();
    out["layers"] = layers
        .iter()
        .zip(&keep)
        .filter(|(_, &k)| k)
        .map(|(l, _)| l.clone())
        .collect();
    out
}

/// La règle des paquets (ticket 5.19), sur des tailles seulement : `sizes[i]` est la taille de
/// l'élément `i` d'une liste JSON, `base` celle du conteneur vide, `results` les rangs des
/// résultats du plus ancien au plus récent (tout autre rang est une couche de l'utilisateur,
/// toujours gardée). Rend, pour chaque rang, s'il est gardé.
pub(crate) fn kept_by_batches(
    base: usize,
    sizes: &[usize],
    results: &[usize],
    budget: usize,
    low: usize,
) -> Vec<bool> {
    let mut is_result = vec![false; sizes.len()];
    for &index in results {
        is_result[index] = true;
    }
    let users: Vec<usize> = (0..sizes.len()).filter(|&i| !is_result[i]).collect();
    let mut count = users.len();
    let mut size = base + users.iter().map(|&i| sizes[i]).sum::<usize>() + count.saturating_sub(1);
    let mut kept: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
    for &index in results {
        size += sizes[index] + usize::from(count > 0);
        count += 1;
        kept.push_back(index);
        if size > budget {
            // Le plus récent reste, même si les couches de l'utilisateur dépassent déjà `low`.
            while size > low && kept.len() > 1 {
                let oldest = kept.pop_front().expect("au moins deux résultats gardés");
                count -= 1;
                size -= sizes[oldest] + usize::from(count > 0);
            }
            if size > budget {
                kept.pop_back();
                count -= 1;
                size -= sizes[index] + usize::from(count > 0);
            }
        }
    }
    let mut keep = vec![false; sizes.len()];
    for &i in users.iter().chain(&kept) {
        keep[i] = true;
    }
    keep
}

/// Les rangs des couches de résultat de `layers`, du plus ancien au plus récent.
pub(crate) fn results_oldest_first(layers: &[Value], work_files: &[WorkFile]) -> Vec<usize> {
    let mut results = results_of(layers, work_files);
    results.sort_by(|a, b| newest_first(b, a));
    results.into_iter().map(|(index, _, _)| index).collect()
}

/// Une couche de résultat : rang dans l'inventaire, date et nom de son fichier.
type ResultKey<'a> = (usize, SystemTime, &'a str);

/// Les couches de résultat de `layers` (source nommée dans `work_files`), dans l'ordre d'entrée.
fn results_of<'a>(layers: &'a [Value], work_files: &[WorkFile]) -> Vec<ResultKey<'a>> {
    layers
        .iter()
        .enumerate()
        .filter_map(|(index, layer)| {
            result_date(layer, work_files).map(|(date, name)| (index, date, name))
        })
        .collect()
}

/// Les plus récentes d'abord : date du fichier décroissante, puis numéro d'étape décroissant (un
/// nom sans numéro après ceux qui en ont un), puis nom décroissant, puis rang dans l'inventaire
/// (le plus haut dans la légende de QGIS, où les nouveaux arrivent en tête, d'abord).
fn newest_first(a: &ResultKey<'_>, b: &ResultKey<'_>) -> Ordering {
    b.1.cmp(&a.1)
        .then_with(|| step_number(b.2).cmp(&step_number(a.2)))
        .then_with(|| b.2.cmp(a.2))
        .then(a.0.cmp(&b.0))
}

/// L'inventaire dans un ordre stable d'une phrase à l'autre, et le nombre de couches de
/// l'utilisateur, qui viennent en tête.
///
/// Les couches de l'utilisateur d'abord, dans l'ordre d'entrée (celui de QGIS) ; puis les couches
/// de résultat (source nommée dans `work_files`), de la plus ancienne à la plus récente, l'ordre
/// exactement inverse de `newest_first`. Seul l'ordre change : chaque couche
/// reste celle d'entrée, à l'octet près, et le reste de l'inventaire aussi.
pub fn stable_order(inventory: Value, work_files: &[WorkFile]) -> (Value, usize) {
    let Some(layers) = inventory.get("layers").and_then(Value::as_array) else {
        return (inventory, 0);
    };
    let mut results = results_of(layers, work_files);
    results.sort_by(|a, b| newest_first(b, a));
    let mut is_result = vec![false; layers.len()];
    for (index, _, _) in &results {
        is_result[*index] = true;
    }
    let mut ordered: Vec<Value> = layers
        .iter()
        .zip(&is_result)
        .filter(|(_, &r)| !r)
        .map(|(l, _)| l.clone())
        .collect();
    let users = ordered.len();
    ordered.extend(results.iter().map(|(index, _, _)| layers[*index].clone()));
    let mut out = inventory.clone();
    out["layers"] = Value::Array(ordered);
    (out, users)
}

/// Longueur de l'identifiant court de départ, en chiffres hexadécimaux : celle de l'entraînement.
const SHORT_HEX: usize = 4;

/// Un identifiant de couche QGIS `nom_<uuid>` (uuid aux tirets remplacés par des soulignés,
/// groupes de 8, 4, 4, 4 et 12 chiffres hexadécimaux) : le nom et les 32 chiffres. `None` pour
/// toute autre forme, et pour un uuid sans nom devant.
fn qgis_uuid_id(id: &str) -> Option<(&str, String)> {
    const UUID: usize = 36;
    let cut = id.len().checked_sub(UUID)?;
    if !id.is_char_boundary(cut) {
        return None;
    }
    let (head, tail) = id.split_at(cut);
    let name = head.strip_suffix('_').filter(|n| !n.is_empty())?;
    let groups: Vec<&str> = tail.split('_').collect();
    let lengths: Vec<usize> = groups.iter().map(|g| g.len()).collect();
    if lengths != [8, 4, 4, 4, 12]
        || !groups
            .iter()
            .all(|g| g.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return None;
    }
    Some((name, groups.concat()))
}

/// La table des identifiants courts montrés au modèle (ticket 5.19).
///
/// Un identifiant QGIS `nom_<uuid>` est montré `nom_<4 premiers chiffres de l'uuid>`, la forme de
/// l'entraînement ; tout autre identifiant est montré tel quel. Deux couches dont les courts se
/// confondent (entre eux, ou avec un identifiant montré tel quel) reçoivent un chiffre de plus,
/// ensemble, jusqu'à être uniques ; au-delà des 32 chiffres, l'identifiant complet. La table ne
/// dépend que de l'ensemble des identifiants, jamais de leur ordre.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShortIds {
    /// Identifiant complet de chaque court qui en diffère.
    full: BTreeMap<String, String>,
    /// Court de chaque identifiant complet qui en a un.
    short: BTreeMap<String, String>,
}

impl ShortIds {
    /// La table des identifiants `ids` (ceux des couches de l'inventaire).
    pub fn of<'a>(ids: impl IntoIterator<Item = &'a str>) -> ShortIds {
        let ids: Vec<&str> = ids.into_iter().collect();
        let split: Vec<Option<(&str, String)>> = ids.iter().map(|id| qgis_uuid_id(id)).collect();
        let mut digits = vec![SHORT_HEX; ids.len()];
        let shown = |digits: &[usize]| -> Vec<String> {
            ids.iter()
                .zip(&split)
                .zip(digits)
                .map(|((id, parts), &n)| match parts {
                    Some((name, hex)) if n <= hex.len() => format!("{name}_{}", &hex[..n]),
                    _ => (*id).to_string(),
                })
                .collect()
        };
        let mut shorts = shown(&digits);
        loop {
            let mut count: HashMap<&str, usize> = HashMap::new();
            for s in &shorts {
                *count.entry(s.as_str()).or_default() += 1;
            }
            let mut longer = false;
            for (i, s) in shorts.iter().enumerate() {
                if count[s.as_str()] > 1 && split[i].is_some() && digits[i] <= 32 {
                    digits[i] += 1;
                    longer = true;
                }
            }
            if !longer {
                break;
            }
            shorts = shown(&digits);
        }
        let mut table = ShortIds::default();
        for (id, s) in ids.iter().zip(shorts) {
            if s != *id {
                table.full.insert(s.clone(), (*id).to_string());
                table.short.insert((*id).to_string(), s);
            }
        }
        table
    }

    /// La table des couches de `inventory`.
    pub fn of_inventory(inventory: &Value) -> ShortIds {
        let layers = inventory.get("layers").and_then(Value::as_array);
        ShortIds::of(
            layers
                .into_iter()
                .flatten()
                .filter_map(|l| l.get("layer_id").and_then(Value::as_str)),
        )
    }

    /// L'inventaire vu par le modèle : chaque `layer_id` remplacé par son court, rien d'autre.
    pub fn shorten(&self, mut inventory: Value) -> Value {
        if let Some(layers) = inventory.get_mut("layers").and_then(Value::as_array_mut) {
            for layer in layers {
                let id = layer.get("layer_id").and_then(Value::as_str);
                if let Some(short) = id.and_then(|id| self.short.get(id)) {
                    layer["layer_id"] = Value::String(short.clone());
                }
            }
        }
        inventory
    }

    /// `text` (une question, une raison de refus) où chaque court de la table, écrit comme un mot
    /// entier (ni lettre, ni chiffre, ni souligné juste avant ou juste après), est remplacé par son
    /// identifiant complet, les plus longs courts d'abord. Un identifiant complet déjà écrit, qui
    /// commence par son court, n'est donc jamais touché.
    pub fn restore_text(&self, text: &str) -> String {
        let is_id = |c: char| c.is_alphanumeric() || c == '_';
        let mut shorts: Vec<(&String, &String)> = self.full.iter().collect();
        shorts.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(b.0)));
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        let mut prev: Option<char> = None;
        'scan: while let Some(c) = rest.chars().next() {
            if !prev.is_some_and(is_id) {
                for (short, full) in &shorts {
                    if let Some(after) = rest.strip_prefix(short.as_str()) {
                        if !after.chars().next().is_some_and(is_id) {
                            out.push_str(full);
                            rest = after;
                            prev = short.chars().last();
                            continue 'scan;
                        }
                    }
                }
            }
            out.push(c);
            rest = &rest[c.len_utf8()..];
            prev = Some(c);
        }
        out
    }

    /// Retraduit vers les identifiants complets tout texte de `value` égal à un court de la table,
    /// à toute profondeur. Un texte qui n'est pas un court de la table reste tel quel (un
    /// identifiant inconnu est refusé ensuite, comme sans traduction).
    pub fn restore(&self, value: &mut Value) {
        match value {
            Value::String(text) => {
                if let Some(full) = self.full.get(text.as_str()) {
                    *text = full.clone();
                }
            }
            Value::Array(items) => items.iter_mut().for_each(|v| self.restore(v)),
            Value::Object(map) => map.values_mut().for_each(|v| self.restore(v)),
            _ => {}
        }
    }
}

/// L'inventaire montré au modèle, et le nombre de couches de l'utilisateur, qui viennent en tête
/// (le moteur garde un instantané juste avant la dernière clé de la dernière d'entre elles).
/// `left_out` : les couches de résultat que le budget a laissées hors de sa vue (ticket 5.33),
/// `{"layer_id", "name"}` aux vrais identifiants QGIS, de la plus ancienne à la plus récente ;
/// jamais montré au modèle, seulement rendu à l'utilisateur.
/// `cut_layers` : dans la vue triée d'un gros projet, les identifiants (tels que montrés au
/// modèle) des couches détaillées dont le plafond a retiré des champs ; vide hors de la vue triée.
/// Jamais montré au modèle : il ne sert qu'au garde-fou des attributs (ticket 5.57).
#[derive(Debug, Clone, PartialEq)]
pub struct ModelInventory {
    pub inventory: Value,
    pub user_layers: usize,
    pub left_out: Vec<Value>,
    pub cut_layers: BTreeSet<String>,
}

/// De `project.inventory` à l'inventaire montré au modèle, avec la table pour retraduire son plan :
/// forme de l'entraînement, ordre stable, identifiants courts (table faite sur toutes les couches,
/// pour qu'un court ne change pas quand une couche sort de la vue), couches intermédiaires
/// (`intermediates`, noms de fichier de sortie, ticket 5.34) retirées et résultats sans valeurs
/// (ticket 5.22), puis
/// budget par paquets (`budget`, seuil bas `low`).
pub fn model_inventory(
    raw: &Value,
    work_files: &[WorkFile],
    intermediates: &HashSet<String>,
    budget: usize,
    low: usize,
) -> (ModelInventory, ShortIds) {
    model_inventory_learned(agent_inventory(raw), work_files, intermediates, budget, low)
}

/// `model_inventory` depuis un inventaire déjà dans la forme apprise (`learned`, sortie
/// d'`agent_inventory`) : ordre stable, identifiants courts, intermédiaires retirés, résultats sans
/// valeurs, budget par paquets.
pub fn model_inventory_learned(
    learned: Value,
    work_files: &[WorkFile],
    intermediates: &HashSet<String>,
    budget: usize,
    low: usize,
) -> (ModelInventory, ShortIds) {
    let (ordered, user_layers) = stable_order(learned, work_files);
    let ids = ShortIds::of_inventory(&ordered);
    let lighter = results_without_values(
        without_intermediates(ordered, work_files, intermediates),
        work_files,
    );
    let inventory = within_budget_by_batches(ids.shorten(lighter.clone()), work_files, budget, low);
    let left_out = left_out_by_budget(&lighter, &inventory, &ids, work_files);
    (
        ModelInventory {
            inventory,
            user_layers,
            left_out,
            cut_layers: BTreeSet::new(),
        },
        ids,
    )
}

/// Les couches de résultat de `lighter` (identifiants complets, avant le budget) absentes de
/// `kept` (identifiants courts, après le budget), dans l'ordre de `lighter` : de la plus ancienne
/// à la plus récente (ticket 5.33). Les intermédiaires de 5.22 sont déjà hors de `lighter`, elles
/// ne comptent donc pas.
fn left_out_by_budget(
    lighter: &Value,
    kept: &Value,
    ids: &ShortIds,
    work_files: &[WorkFile],
) -> Vec<Value> {
    fn layers(v: &Value) -> impl Iterator<Item = &Value> {
        v.get("layers")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
    }
    let shown: HashSet<&str> = layers(kept)
        .filter_map(|l| l.get("layer_id").and_then(Value::as_str))
        .collect();
    layers(lighter)
        .filter(|layer| result_date(layer, work_files).is_some())
        .filter_map(|layer| {
            let id = layer.get("layer_id").and_then(Value::as_str)?;
            let short = ids.short.get(id).map_or(id, String::as_str);
            if shown.contains(short) {
                return None;
            }
            // Un nom absent ou blanc serait ignoré par l'extension : l'identifiant le remplace.
            let name = layer
                .get("name")
                .and_then(Value::as_str)
                .filter(|n| !n.trim().is_empty())
                .unwrap_or(id);
            Some(json!({"layer_id": id, "name": name}))
        })
        .collect()
}

/// L'inventaire sans les couches de résultat dont le fichier source est dans `intermediates`
/// (tickets 5.22 et 5.34) : les sorties d'une étape qu'une étape exécutée du même plan a
/// consommées (`step:k`). Le lien passe par le fichier, jamais par l'id, que QGIS renouvelle à
/// chaque ouverture ; une copie du rejeu (`replay/`, même nom) est reconnue de même. Une couche de
/// l'utilisateur (source hors des fichiers de travail) n'est jamais retirée, même citée par
/// l'ensemble. Ordre et couches gardées intacts.
pub fn without_intermediates(
    mut inventory: Value,
    work_files: &[WorkFile],
    intermediates: &HashSet<String>,
) -> Value {
    if intermediates.is_empty() {
        return inventory;
    }
    if let Some(layers) = inventory.get_mut("layers").and_then(Value::as_array_mut) {
        layers.retain(|layer| {
            !result_date(layer, work_files)
                .is_some_and(|(_, source)| intermediates.contains(source))
        });
    }
    inventory
}

/// L'inventaire où les champs des couches de résultat n'ont plus de clé `values` (ticket 5.22) :
/// la forme d'un champ texte trop varié, déjà apprise. Les couches de l'utilisateur gardent leurs
/// valeurs ; rien d'autre ne change.
pub fn results_without_values(mut inventory: Value, work_files: &[WorkFile]) -> Value {
    if let Some(layers) = inventory.get_mut("layers").and_then(Value::as_array_mut) {
        for layer in layers {
            if result_date(layer, work_files).is_none() {
                continue;
            }
            if let Some(fields) = layer.get_mut("fields").and_then(Value::as_array_mut) {
                for field in fields {
                    if let Some(map) = field.as_object_mut() {
                        map.remove("values");
                    }
                }
            }
        }
    }
    inventory
}

/// Numéro d'étape en tête d'un nom de fichier de résultat (`21-analysis.intersect.gpkg` donne
/// 21) ; `None` sans numéro, qui se range avant tout numéro (donc après en ordre décroissant).
fn step_number(name: &str) -> Option<u64> {
    let digits: &str = &name[..name.bytes().take_while(u8::is_ascii_digit).count()];
    digits.parse().ok()
}

/// Date et nom du fichier d'une couche de résultat ; `None` pour une couche de l'utilisateur.
///
/// Le lien passe par le nom du fichier, dernier segment de `source` : celle d'un vecteur est un
/// nom seul, celle d'un raster un chemin relatif au projet (`p.cassini/1-terrain.slope.tif`,
/// ticket 4.3).
fn result_date<'a>(layer: &'a Value, work_files: &[WorkFile]) -> Option<(SystemTime, &'a str)> {
    let source = layer.get("source").and_then(Value::as_str)?;
    let name = source.rsplit('/').next().unwrap_or(source);
    let file = work_files.iter().find(|f| f.name == name)?;
    Some((file.modified, name))
}

/// L'inventaire de `project.inventory` dans la forme de l'entraînement.
pub fn agent_inventory(raw: &Value) -> Value {
    let layers: Vec<Value> = raw
        .get("layers")
        .and_then(Value::as_array)
        .map(|layers| layers.iter().map(layer).collect())
        .unwrap_or_default();
    let mut project = Map::new();
    if let Some(name) = text(raw, "project_name").filter(|n| !n.is_empty()) {
        project.insert("name".into(), json!(name));
    }
    if let Some(code) = text(raw, "project_crs").and_then(epsg) {
        project.insert("epsg".into(), json!(code));
    }
    if let Some(code) = raw.get("extent").and_then(utm_epsg) {
        project.insert("utm_epsg".into(), json!(code));
    }
    // L'extension ne parcourt pas le disque : aucun fichier non ouvert n'est connu ici. Le noyau
    // remplit la liste depuis le dossier du projet (`with_unloaded_files`, bug 11).
    json!({"project": project, "layers": layers, "unloaded_files": []})
}

/// Code EPSG du fuseau UTM normal du centre de l'emprise en degrés WGS84 (`extent.lonlat`,
/// reprojetée par QGIS, `crs` = `EPSG:4326`) : 326xx au nord, 327xx au sud. Le noyau ne
/// convertit aucune coordonnée (AD-19) : il lit une longitude et une latitude déjà en degrés et
/// en tire un numéro de fuseau. Le centre décide quand l'emprise chevauche deux fuseaux. Rien
/// quand l'emprise manque, n'a pas le code `EPSG:4326`, est illisible (valeur non finie, hors
/// bornes, ouest après est, sud après nord), couvre plus de deux fuseaux (plus de 12° de
/// longitude : une couche du monde, ou une emprise qui passe l'antiméridien et s'étend de -180 à
/// 180) ou que son centre sort du domaine de l'UTM (80° S à 84° N).
/// Largeur en longitude au-delà de laquelle l'emprise couvre plus de deux fuseaux UTM.
const MAX_UTM_SPAN_DEGREES: f64 = 12.0;

pub(crate) fn utm_epsg(extent: &Value) -> Option<u32> {
    use crate::geodesy::{utm_zone, MAX_LATITUDE, MIN_LATITUDE};
    let lonlat = extent.get("lonlat")?;
    if !lonlat
        .get("crs")
        .and_then(Value::as_str)
        .is_some_and(|c| c.eq_ignore_ascii_case("EPSG:4326"))
    {
        return None;
    }
    let get = |key: &str| {
        lonlat
            .get(key)
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite())
    };
    let (west, south, east, north) = (get("west")?, get("south")?, get("east")?, get("north")?);
    let lon_ok = |v: f64| (-180.0..=180.0).contains(&v);
    let lat_ok = |v: f64| (-90.0..=90.0).contains(&v);
    if !(lon_ok(west) && lon_ok(east) && lat_ok(south) && lat_ok(north)) {
        return None;
    }
    if west > east || south > north || east - west > MAX_UTM_SPAN_DEGREES {
        return None;
    }
    let (lon, lat) = ((west + east) / 2.0, (south + north) / 2.0);
    if !(MIN_LATITUDE..=MAX_LATITUDE).contains(&lat) {
        return None;
    }
    let base = if lat >= 0.0 { 32600 } else { 32700 };
    Some(base + u32::from(utm_zone(lat, lon)))
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

/// `EPSG:2154` donne `2154` ; un autre SCR (`IGNF:LAMB93`) ne donne rien.
pub(crate) fn epsg(authid: &str) -> Option<u64> {
    let (authority, code) = authid.split_once(':')?;
    if !authority.eq_ignore_ascii_case("EPSG") || code.is_empty() {
        return None;
    }
    if !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    code.parse().ok()
}

fn layer(raw: &Value) -> Value {
    let mut out = Map::new();
    for key in ["layer_id", "name", "source"] {
        if let Some(v) = text(raw, key) {
            out.insert(key.into(), json!(v));
        }
    }
    if let Some(code) = text(raw, "crs").and_then(epsg) {
        out.insert("epsg".into(), json!(code));
    }
    let kind = text(raw, "kind");
    if let Some(k @ ("vector" | "raster")) = kind {
        out.insert("kind".into(), json!(k));
    }
    if kind == Some("raster") {
        // Un raster n'a ni géométrie ni champs, quoi que dise la sortie brute.
        out.insert("geometry".into(), Value::Null);
        out.insert("fields".into(), json!([]));
        return Value::Object(out);
    }
    if let Some(g) = raw.get("geometry") {
        let shape = g.as_str().and_then(geometry);
        out.insert("geometry".into(), shape.map_or(Value::Null, |s| json!(s)));
    }
    if let Some(n) = raw.get("feature_count").and_then(Value::as_u64) {
        out.insert("feature_count".into(), json!(n));
    }
    if let Some(fields) = raw.get("fields").and_then(Value::as_array) {
        let fields: Vec<Value> = fields.iter().filter_map(field).collect();
        out.insert("fields".into(), json!(fields));
    }
    Value::Object(out)
}

/// Nom WKB de QGIS ramené aux six géométries de l'entraînement ; `None` pour une couche
/// sans géométrie ou d'une géométrie inconnue.
pub(crate) fn geometry(wkb: &str) -> Option<&'static str> {
    let mut base = wkb.trim();
    for suffix in ["25D", "ZM", "Z", "M"] {
        if let Some(stripped) = base.strip_suffix(suffix) {
            base = stripped;
            break;
        }
    }
    Some(match base {
        "Point" => "Point",
        "MultiPoint" => "MultiPoint",
        "LineString" | "CircularString" | "CompoundCurve" => "LineString",
        "MultiLineString" | "MultiCurve" => "MultiLineString",
        "Polygon" | "CurvePolygon" | "Triangle" => "Polygon",
        "MultiPolygon" | "MultiSurface" | "PolyhedralSurface" | "TIN" => "MultiPolygon",
        _ => return None,
    })
}

/// Type QGIS sans précision de longueur, en minuscules : `VARCHAR(80)` donne `varchar`.
fn base_type(qgis_type: &str) -> String {
    qgis_type
        .split('(')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
}

/// Type de l'entraînement : `integer`, `number`, ou `string` (tout le reste, dates comprises).
pub(crate) fn field_type(qgis_type: &str) -> &'static str {
    match base_type(qgis_type).as_str() {
        "integer" | "integer64" | "int" | "int2" | "int4" | "int8" | "int16" | "int32"
        | "tinyint" | "smallint" | "mediumint" | "bigint" | "serial" | "bigserial" | "long"
        | "longlong" | "short" | "uint" | "qlonglong" | "qulonglong" => "integer",
        "real" | "double" | "double precision" | "float" | "float4" | "float8" | "numeric"
        | "decimal" => "number",
        _ => "string",
    }
}

/// Seuls les champs texte portent des valeurs (une date, un booléen n'en portent pas).
pub(crate) fn is_text(qgis_type: &str) -> bool {
    matches!(
        base_type(qgis_type).as_str(),
        "string"
            | "text"
            | "varchar"
            | "char"
            | "character"
            | "character varying"
            | "nvarchar"
            | "bpchar"
            | "citext"
            | "qstring"
    )
}

fn field(raw: &Value) -> Option<Value> {
    let name = text(raw, "name")?;
    let qgis_type = text(raw, "type").unwrap_or_default();
    let mut out = json!({"name": name, "type": field_type(qgis_type)});
    if is_text(qgis_type) {
        if let Some(values) = raw.get("values").and_then(Value::as_array) {
            let mut kept: Vec<&str> = values
                .iter()
                .filter_map(Value::as_str)
                .filter(|v| !v.is_empty())
                .collect();
            kept.sort_unstable();
            kept.dedup();
            if !kept.is_empty() && kept.len() <= MAX_VALUES {
                out["values"] = json!(kept);
            }
        }
    }
    Some(out)
}

/// La vue du modèle pour `request` d'un projet sans journal (bug 18) : l'inventaire `learned`
/// (forme apprise), dont `unloaded_files` montre au plus `MAX_UNLOADED_FILES` des fichiers
/// `data` choisis pour la demande (`with_unloaded_files`), sans fichier de travail, sans
/// intermédiaire, sans dernier plan, sans couche réclamée et avec les bornes par défaut. C'est la
/// vue que `plan.propose` montre quand ces entrées du journal sont vides, et celle que
/// `cassini plan` et le banc des mesures montrent : une seule fonction pour les trois chemins.
pub fn fresh_view(learned: Value, data: &[DataFile], request: &str) -> (ModelInventory, ShortIds) {
    project_view(
        learned,
        data,
        &[],
        &HashSet::new(),
        &LastPlan::default(),
        request,
        &[],
    )
}

/// La vue du modèle pour `request` : les fichiers `data` choisis pour la demande
/// (`with_unloaded_files`) avant la vue triée, qui les compte donc dans ses budgets, puis
/// `sorted_view_learned` sur `work_files`, `intermediates`, `last` et les couches réclamées
/// `wanted`, avec les bornes par défaut. Seule construction de la vue : `plan.propose`
/// (`Snapshot::view`) et `fresh_view` l'appellent.
pub(crate) fn project_view(
    learned: Value,
    data: &[DataFile],
    work_files: &[WorkFile],
    intermediates: &HashSet<String>,
    last: &LastPlan,
    request: &str,
    wanted: &[String],
) -> (ModelInventory, ShortIds) {
    sorted_view_learned(
        with_unloaded_files(learned, data, request),
        work_files,
        intermediates,
        last,
        request,
        wanted,
        &ViewLimits::default(),
    )
}

#[cfg(test)]
mod tests;

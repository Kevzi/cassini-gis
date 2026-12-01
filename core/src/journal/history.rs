//! Lecture du journal : historique, fichiers de sortie, dernier plan.

use super::*;

/// Voir `Session::history` ; lit le journal `path`.
pub(crate) fn history_of(path: &Path, limit: usize) -> Vec<Value> {
    let Ok(bytes) = fs::read(path) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    let mut kept: Vec<Value> = content_lines(&text)
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter_map(|line| {
            let command = line.get("id")?.as_str()?;
            let mut entry = json!({
                "step": line.get("step").cloned().unwrap_or(Value::Null),
                "command": command,
                // Des paramètres longs (géométries, listes de points) sont résumés comme un
                // résultat : la réponse à `session.hello` reste courte.
                "params": summarize(&line.get("params").cloned().unwrap_or_else(|| json!({}))),
            });
            for key in [
                "result",
                "error",
                "cancelled",
                "origin",
                "plan_step",
                "layer_id",
                "at",
            ] {
                if let Some(v) = line.get(key) {
                    entry[key] = v.clone();
                }
            }
            Some(entry)
        })
        .collect();
    let skip = kept.len().saturating_sub(limit);
    kept.drain(..skip);
    kept
}

/// Ids des étapes déjà journalisées, dans l'ordre (vide si illisible).
pub(super) fn journal_ids(path: &Path) -> Vec<String> {
    let text = fs::read_to_string(path).unwrap_or_default();
    content_lines(&text)
        .map(|l| {
            serde_json::from_str::<Value>(l)
                .ok()
                .and_then(|v| v.get("id").and_then(Value::as_str).map(str::to_string))
                .unwrap_or_default()
        })
        .collect()
}

/// Extensions des fichiers compagnons qu'écrit un Shapefile à côté de son `.shp`.
pub(super) const SHAPEFILE_COMPANIONS: [&str; 5] = [".shx", ".dbf", ".prj", ".cpg", ".qix"];

/// Le fichier de sortie `file` et, pour un Shapefile, ses fichiers compagnons (même radical) :
/// tout ce que l'écriture de cette sortie dépose dans le dossier de travail.
pub(crate) fn output_family(file: &str) -> Vec<String> {
    let mut family = vec![file.to_string()];
    if let Some(stem) = file.strip_suffix(".shp") {
        family.extend(
            SHAPEFILE_COMPANIONS
                .iter()
                .map(|ext| format!("{stem}{ext}")),
        );
    }
    family
}

/// Nom du fichier de sortie `name` de l'étape `step`.
pub(super) fn output_file(
    step: usize,
    id: &str,
    outputs: &[String],
    name: &str,
    ext: &str,
) -> String {
    if outputs.len() == 1 {
        format!("{step}-{id}{ext}")
    } else {
        format!("{step}-{id}-{name}{ext}")
    }
}

/// Noms des fichiers de sortie intermédiaires d'après le journal `journal` (ticket 5.34) : les
/// sorties d'une étape de plan qu'une étape réussie du même plan, qui rend une couche, a consommées.
///
/// Un plan est une suite de lignes portant `plan_step`, qui commence à 1 ; une ligne sans la clé
/// (appel hors plan, journal ancien) n'appartient à aucun plan. Une étape consomme une sortie
/// antérieure du même plan quand une valeur de premier niveau de ses `params` (où le noyau a déjà
/// résolu `step:k` ou `step:k.layer_id`) est le `layer_id` rendu par cette étape antérieure, ou une
/// sortie entière qui le porte. Les noms sont ceux de `output_file`, que le rejeu reprend sous
/// `replay/`. Journal absent ou illisible : aucun nom ; une ligne illisible ne cache rien.
pub fn intermediate_files(registry: &Registry, journal: &Path) -> HashSet<String> {
    let mut hidden = HashSet::new();
    let Ok(bytes) = fs::read(journal) else {
        return hidden;
    };
    let text = String::from_utf8_lossy(&bytes);
    // Couches rendues par les étapes déjà lues du plan en cours : id -> fichiers de sortie.
    let mut produced: HashMap<String, Vec<String>> = HashMap::new();
    // Ids des étapes déjà lues, pour lire un repère `out:<k>.<n>` (vide pour une ligne illisible).
    let mut prior: Vec<String> = Vec::new();
    for (i, raw) in content_lines(&text).enumerate() {
        let step = i + 1;
        let line = serde_json::from_str::<Value>(raw).ok();
        let id_here = line
            .as_ref()
            .and_then(|l| l.get("id"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        prior.push(id_here);
        let earlier = &prior[..i];
        let Some(line) = line else {
            continue;
        };
        let plan_step = line.get("plan_step").and_then(Value::as_u64);
        if plan_step.is_none_or(|n| n <= 1) {
            produced.clear();
        }
        if plan_step.is_none() {
            continue;
        }
        // La reprojection dictée d'un MNT (ticket 33) n'a pas de couche : son GeoTIFF est un
        // intermédiaire du plan.
        if line.get("id").and_then(Value::as_str) == Some(REPROJECT_WORK)
            && line.get("error").is_none()
            && line.get("cancelled").is_none()
        {
            hidden.insert(output_file(
                step,
                REPROJECT_WORK,
                &["out".to_string()],
                "out",
                ".tif",
            ));
            continue;
        }
        let Some(layer_id) = line.get("layer_id").and_then(Value::as_str) else {
            continue;
        };
        if line.get("error").is_some() || line.get("cancelled").is_some() {
            continue;
        }
        if let Some(Value::Object(params)) = line.get("params") {
            for value in params.values() {
                let consumed = match value {
                    Value::String(s) => Some(s.as_str()),
                    Value::Object(output) => output.get("layer_id").and_then(Value::as_str),
                    _ => None,
                };
                if let Some(files) = consumed.and_then(|id| produced.get(id)) {
                    hidden.extend(files.iter().cloned());
                }
            }
        }
        let Some(id) = line.get("id").and_then(Value::as_str) else {
            continue;
        };
        let mut files: Vec<String> = registry
            .spec(id)
            .map(|spec| {
                let ext = spec.output_ext_for(line.get("params").unwrap_or(&Value::Null));
                spec.output_params
                    .iter()
                    .map(|name| output_file(step, id, &spec.output_params, name, ext))
                    .collect()
            })
            .unwrap_or_default();
        // Une couche ouverte sur la sortie d'une étape antérieure (`layer.open_raster` dictée
        // après un raster du noyau, ticket 4.9, `layer.open_vector` après un GeoJSON, AD-30) est
        // reconnue par ce fichier-là.
        if let (OPEN_RASTER | OPEN_VECTOR, Some(Value::Object(params))) = (id, line.get("params")) {
            files.extend(
                params
                    .values()
                    .filter_map(Value::as_str)
                    .filter_map(|r| reference_file(registry, r, earlier)),
            );
        }
        produced.insert(layer_id.to_string(), files);
    }
    hidden
}

/// Lignes de plan, puis lignes hors plan, d'avant le plan en cours.
pub(super) type EarlierLines = (Vec<(usize, Value)>, Vec<(usize, Value)>);

/// Lignes du journal `journal` écrites avant la ligne `start` où le plan en cours a commencé,
/// avec leur étape : d'abord celles d'un plan (`plan_step` présent, les plans précédents), puis les
/// autres (hors plan), que seuls les retraits de couche intéressent. Ligne illisible ignorée ;
/// journal absent ou plan sans début connu : rien.
pub(super) fn earlier_plan_lines(journal: &Path, start: Option<usize>) -> EarlierLines {
    let (Some(start), Ok(bytes)) = (start, fs::read(journal)) else {
        return (Vec::new(), Vec::new());
    };
    let text = String::from_utf8_lossy(&bytes);
    content_lines(&text)
        .enumerate()
        .take_while(|(i, _)| i + 1 < start)
        .filter_map(|(i, raw)| Some((i + 1, serde_json::from_str::<Value>(raw).ok()?)))
        .partition(|(_, line)| line.get("plan_step").is_some())
}

/// Lignes du plan en cours d'après le journal `journal`, pour un export à la place `plan_step`
/// = k (entrée 7.9), avec leur étape au journal. En remontant depuis la fin du journal, il faut
/// trouver exactement les étapes k-1, k-2, …, 1 de suite, chacune suivie des seules lignes que le
/// noyau dicte après elle (ouvertures, mises en forme), toutes à la même place ; la première ligne
/// doit être au plus tôt `start`, la ligne où la session a commencé ce plan. Sinon (ligne hors
/// plan ou illisible au milieu, place manquante, plan commencé ailleurs) : aucune ligne.
pub(super) fn current_plan(
    registry: &Registry,
    journal: &Path,
    plan_step: usize,
    start: Option<usize>,
) -> Vec<(usize, Value)> {
    let (Some(start), Ok(bytes)) = (start, fs::read(journal)) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    let all: Vec<&str> = content_lines(&text).collect();
    let mut lines: Vec<(usize, Value)> = Vec::new();
    let mut expected = plan_step.saturating_sub(1);
    for (i, raw) in all.iter().enumerate().rev() {
        let Some(line) = serde_json::from_str::<Value>(raw).ok() else {
            if expected == 0 {
                break;
            }
            return Vec::new();
        };
        let id = line.get("id").and_then(Value::as_str).unwrap_or_default();
        // La conversion d'un point dictée après la reprojection (ticket 33) n'est pas une étape du
        // plan : elle porte la place de la commande qui la suit, comme la reprojection. Une
        // conversion du plan, elle, porte sa propre place, jamais celle d'une ligne déjà reçue.
        let dictated = registry.spec(id).is_some_and(|spec| spec.dictated_by_core)
            || (id == TRANSFORM_POINT
                && !lines.is_empty()
                && line.get("plan_step").and_then(Value::as_u64) == Some(expected as u64 + 1));
        let found = line.get("plan_step").and_then(Value::as_u64);
        // Plan complet : seule la reprojection dictée avant l'étape 1, de ce plan, reste à lire.
        if expected == 0 {
            if dictated && found == Some(1) && !lines.is_empty() && i + 1 >= start {
                lines.push((i + 1, line));
                continue;
            }
            break;
        }
        // Une reprojection dictée AVANT sa commande (ticket 33) a la place de la ligne qui la
        // suit, déjà reçue : elle n'ouvre pas une nouvelle place.
        if dictated && !lines.is_empty() && found == Some(expected as u64 + 1) {
            lines.push((i + 1, line));
            continue;
        }
        if found != Some(expected as u64) {
            return Vec::new();
        }
        lines.push((i + 1, line));
        if !dictated {
            expected -= 1;
        }
    }
    lines.reverse();
    match lines.first() {
        Some((first, _)) if expected == 0 && *first >= start => lines,
        _ => Vec::new(),
    }
}

/// Le dernier plan exécuté d'après le journal `journal` (ticket 5.48), pour la vue triée : les
/// fichiers de sortie de ses étapes réussies (`results`, noms de `output_file`, que le rejeu reprend
/// sous `replay/`) et les couches qu'il cite (`cited` : valeurs texte de premier niveau de ses
/// `params`, et `layer_id` d'une sortie entière, hors couches qu'il a produites lui-même).
///
/// Le dernier plan est la suite de lignes à `plan_step` qui part de la dernière ligne à
/// `plan_step` 1 ; l'ouverture dictée d'une sortie (`layer.open_raster`, `layer.open_vector`), qui
/// porte la place de l'étape qu'elle suit, n'en commence pas un. Une ligne hors plan est ignorée.
/// Journal absent ou illisible : plan vide ; une ligne illisible ne compte pas.
pub fn last_plan(registry: &Registry, journal: &Path) -> crate::agent_inventory::LastPlan {
    let mut plan = crate::agent_inventory::LastPlan::default();
    let Ok(bytes) = fs::read(journal) else {
        return plan;
    };
    let text = String::from_utf8_lossy(&bytes);
    let mut lines: Vec<(usize, Value)> = Vec::new();
    for (i, raw) in content_lines(&text).enumerate() {
        let Some(line) = serde_json::from_str::<Value>(raw).ok() else {
            continue;
        };
        let Some(plan_step) = line.get("plan_step").and_then(Value::as_u64) else {
            continue;
        };
        let id = line.get("id").and_then(Value::as_str).unwrap_or_default();
        if plan_step <= 1 && !matches!(id, OPEN_RASTER | OPEN_VECTOR) {
            lines.clear();
        }
        lines.push((i + 1, line));
    }
    let produced: HashSet<&str> = lines
        .iter()
        .filter_map(|(_, l)| l.get("layer_id").and_then(Value::as_str))
        .collect();
    for (step, line) in &lines {
        if let Some(Value::Object(params)) = line.get("params") {
            for value in params.values() {
                let cited = match value {
                    Value::String(s) => Some(s.as_str()),
                    Value::Object(output) => output.get("layer_id").and_then(Value::as_str),
                    _ => None,
                };
                if let Some(id) = cited.filter(|id| !produced.contains(id)) {
                    plan.cited.insert(id.to_string());
                }
            }
        }
        if line.get("error").is_some() || line.get("cancelled").is_some() {
            continue;
        }
        let Some(id) = line.get("id").and_then(Value::as_str) else {
            continue;
        };
        if let Some(spec) = registry.spec(id) {
            let ext = spec.output_ext_for(line.get("params").unwrap_or(&Value::Null));
            plan.results.extend(
                spec.output_params
                    .iter()
                    .map(|name| output_file(*step, id, &spec.output_params, name, ext)),
            );
        }
    }
    plan
}

/// Nom du fichier de sortie désigné par le repère `out:<k>.<n>`, d'après `prior`, les ids des
/// étapes du journal (l'étape 1 en premier) ; `None` si le repère ne désigne aucune sortie. Une
/// commande dont l'extension dépend de ses paramètres (`output_ext_from`, `data.convert`) n'est
/// pas désignable ainsi : `prior` n'en porte pas les paramètres, et deviner l'extension
/// désignerait un fichier qui n'existe pas.
pub(super) fn reference_file(
    registry: &Registry,
    reference: &str,
    prior: &[String],
) -> Option<String> {
    let (k, n) = reference
        .strip_prefix("out:")
        .and_then(|r| r.split_once('.'))
        .filter(|(k, n)| {
            [k, n]
                .iter()
                .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        })
        .and_then(|(k, n)| Some((k.parse::<usize>().ok()?, n.parse::<usize>().ok()?)))?;
    if k == 0 || n == 0 {
        return None;
    }
    let id = prior.get(k - 1)?;
    let spec = registry.spec(id)?;
    if spec.output_ext_by.is_some() {
        return None;
    }
    let outputs = &spec.output_params;
    let name = outputs.get(n - 1)?;
    Some(output_file(k, id, outputs, name, &spec.output_ext))
}

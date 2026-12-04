//! Plans de l'agent sur le canal (AD-5, AD-23) : `plan.propose`, `plan.execute`,
//! `plan.reject`, la notification `plan.step`, et la liste des modèles `agent.models`.
//!
//! Le noyau garde le plan : l'extension ne renvoie que son `plan_id`, si bien que le plan
//! montré est le plan exécuté. Un seul plan attend à la fois ; une nouvelle proposition
//! l'efface, `plan.execute` et `plan.reject` le consomment. Chaque étape passe par
//! `Session::call` (journal, chemins, annulation), une à la fois, les références `step:k`
//! étant résolues depuis les sorties déjà obtenues : le journal garde les valeurs résolues,
//! sauf un raster (`RasterPath`), dont `step:k` devient le repère `out:<ligne du journal>.1`.
//! Avant d'être gardé, le plan du modèle est complété par les conversions de points
//! (`plan_completion`, ticket 11.22) : seul `plan.propose` le fait, jamais `command.run`.
//! Avant tout, le garde-fou des fichiers (`file_guard`, bug 11) change en question un
//! `layer.add` sur un fichier ni montré au modèle ni écrit dans la demande.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{json, Value};

use super::{invalid_params, is_available, Channel, RpcError, State};
use crate::agent_inventory::{
    agent_inventory, data_files, project_view, DataFile, LastPlan, ModelInventory, ShortIds,
    WorkFile,
};
use crate::dem::epsg_of;
use crate::error::ErrorReport;
use crate::exec::Executor;
use crate::file_guard::guard_files;
use crate::journal::{intermediate_files, last_plan};
use crate::plan::{raster_markers, resolve_references, Plan};
use crate::plan_completion::{complete_conversions, TRANSFORM_POINT};
use crate::registry::{Registry, RegistryError, RunsIn};

/// Ce qui compose un plan depuis une demande en langage naturel (port du noyau ; son
/// implémentation par le modèle local vit hors de `core`, qui ne dépend pas de l'IA).
pub trait Composer {
    /// Compose le plan de `request`. `inventory` demande l'inventaire du projet à
    /// l'extension (`project.inventory`, hors journal) et le rend tel que le modèle doit le voir
    /// (`ModelInventory` : forme apprise, ordre stable, identifiants courts, budget) : à appeler
    /// seulement une fois prêt à composer, pour qu'un modèle absent ne coûte aucun ordre. Les
    /// identifiants du plan rendu sont retraduits par le noyau (ticket 5.19). Le plan rendu est
    /// vérifié ensuite par le noyau ; un refus du modèle se rend en erreur `agent.refused`, une
    /// question (`Plan::Question`) en résultat `{"question", "source"}`, sans `plan_id` : elle n'est
    /// jamais gardée, donc jamais exécutable. `model` est un nom de la liste de `models`
    /// (comparé tel quel) ; absent, le premier modèle sans problème. `available` : les
    /// identifiants des commandes que la session peut exécuter (la règle `is_available`, AD-7) ;
    /// le modèle n'en décrit pas d'autres, et un plan qui en nomme une reste refusé par `verify`.
    fn compose(
        &self,
        registry: &Registry,
        available: &BTreeSet<String>,
        request: &str,
        model: Option<&str>,
        inventory: &mut dyn FnMut() -> Result<ModelInventory, ErrorReport>,
    ) -> Result<Plan, ErrorReport>;

    /// Préchauffage (ticket 34) : prépare, pour `available`, la tâche qui charge le modèle et lit
    /// la partie fixe de l'invite avant la première demande. La tâche rendue ne lit rien du
    /// compositeur ni du registre (elle part dans un fil à part) et ne rend jamais d'erreur : un
    /// modèle absent se dira à la première vraie demande. Par défaut, rien à préchauffer.
    fn warmup(
        &self,
        _registry: &Registry,
        _available: &BTreeSet<String>,
    ) -> Option<Box<dyn FnOnce() + Send>> {
        None
    }

    /// Préchauffage avec l'inventaire (ticket 34, conception B) : comme `warmup`, pour la vue
    /// `view` de l'inventaire du projet, lue par le noyau sans demande. La tâche rendue lit
    /// l'invite complète (tête et inventaire), sans toucher au compositeur. `None` : le noyau
    /// retombe sur la tâche de `warmup`, la tête seule.
    fn warm_inventory(
        &self,
        _registry: &Registry,
        _available: &BTreeSet<String>,
        _view: &ModelInventory,
    ) -> Option<Box<dyn FnOnce() + Send>> {
        None
    }

    /// Les modèles que l'utilisateur peut choisir, triés par nom : chacun
    /// `{"file", "size_bytes"}` et un `problem` facultatif. Ni dossier ni chemin (AD-9).
    /// Écart assumé à AD-15 (2026-10-18) : rendu hors registre, jamais journalisé.
    fn models(&self, registry: &Registry) -> Result<Vec<Value>, ErrorReport>;
}

fn unavailable() -> RpcError {
    RpcError::coded(
        "agent.unavailable",
        "L'agent n'est pas disponible dans ce noyau : aucune composition de plan n'y est branchée."
            .to_string(),
    )
}

/// Variable qui coupe le préchauffage du modèle à l'ouverture de la session.
pub(super) const NO_WARMUP_ENV: &str = "CASSINI_NO_WARMUP";

/// Lance le préchauffage du modèle dans un fil détaché, juste après la réponse à `session.hello`.
/// Le canal JSON-RPC ne se bloque pas (AD-4) : seule la lecture de l'inventaire, courte, se fait
/// ici, comme celle de `plan.propose` mais sans demande, hors journal ; une demande reçue pendant
/// cette lecture reçoit `session.busy`. L'invite est ensuite lue dans un fil à part, et une demande
/// qui arrive pendant cette lecture attend le verrou du moteur. Un inventaire illisible (commande
/// non annoncée, erreur de l'extension) laisse le préchauffage de la tête seule. Aucun message,
/// aucune erreur ne remonte. Rend la poignée du fil lancé : `serve` l'attend avant de rendre la
/// main (ticket 17 du backlog).
pub(super) fn warm(state: &State<'_>) -> Option<std::thread::JoinHandle<()>> {
    if std::env::var_os(NO_WARMUP_ENV).is_some() {
        return None;
    }
    let composer = state.composer?;
    let available = available_commands(state);
    // Modèle absent ou illisible : rien à préchauffer, et aucun ordre n'est donné à l'extension.
    let head_only = composer.warmup(state.registry, &available)?;
    let job = read_view_for_warmup(state)
        .and_then(|view| composer.warm_inventory(state.registry, &available, &view))
        .unwrap_or(head_only);
    // Un fil qui ne démarre pas n'est pas une erreur : la première demande paiera.
    std::thread::Builder::new()
        .name("cassini-warmup".to_string())
        .spawn(job)
        .ok()
}

/// La vue de l'inventaire telle que `plan.propose` la montrerait pour une demande vide, ou `None`
/// si l'extension n'annonce pas `project.inventory` ou si la lecture échoue.
fn read_view_for_warmup(state: &State<'_>) -> Option<ModelInventory> {
    if !state.announced.contains("project.inventory") {
        return None;
    }
    state.link.warming.set(true);
    let raw = Channel {
        link: state.link.clone(),
    }
    .execute("project.inventory", json!({}));
    state.link.warming.set(false);
    let raw = raw.ok()?;
    let work_dir = state.session.as_ref().map(|s| s.work_dir().to_path_buf());
    let project_dir = state
        .session
        .as_ref()
        .map(|s| s.project_dir().to_path_buf());
    let journal = state.session.as_ref().map(|s| s.journal_path());
    let registry = state.registry;
    let now = Snapshot {
        learned: agent_inventory(&raw),
        files: work_dir.as_deref().map(work_files).unwrap_or_default(),
        data: project_dir.as_deref().map(data_files).unwrap_or_default(),
        intermediates: journal
            .as_deref()
            .map(|j| intermediate_files(registry, j))
            .unwrap_or_default(),
        last: journal
            .as_deref()
            .map(|j| last_plan(registry, j))
            .unwrap_or_default(),
    };
    Some(now.view("", &[]).0)
}

/// Les commandes que la session peut exécuter (règle d'AD-7), montrées au modèle.
fn available_commands(state: &State<'_>) -> BTreeSet<String> {
    state
        .registry
        .specs()
        .filter(|spec| is_available(state, &spec.id, spec.runs_in))
        .map(|spec| spec.id.clone())
        .collect()
}

/// `agent.models` : les modèles du dossier des modèles, sans chemin, hors journal.
pub(super) fn models(state: &State<'_>) -> Result<Value, RpcError> {
    let Some(composer) = state.composer else {
        return Err(unavailable());
    };
    let models = composer
        .models(state.registry)
        .map_err(RpcError::business)?;
    Ok(json!({"models": models}))
}

/// Le plan en attente de validation.
pub(super) struct Pending {
    id: String,
    plan: Plan,
}

fn plan_unknown() -> RpcError {
    RpcError::coded(
        "plan.unknown",
        "Aucun plan en attente ne porte cet identifiant : rien n'est exécuté.".to_string(),
    )
}

fn plan_id(params: Option<&Value>) -> Result<&str, RpcError> {
    params
        .and_then(|p| p.get("plan_id"))
        .and_then(Value::as_str)
        .ok_or_else(|| invalid_params("plan_id doit être un identifiant."))
}

fn plan_invalid(step: usize, message: String) -> ErrorReport {
    ErrorReport {
        code: "agent.plan_invalid".to_string(),
        message,
        step: Some(step),
    }
}

/// Vérifie un plan : `check_plan`, puis la disponibilité de chaque commande (AD-7).
/// Rien n'est réparé.
fn verify(state: &State<'_>, plan: &Plan) -> Result<(), ErrorReport> {
    state
        .registry
        .check_plan(plan)
        .map_err(|e| plan_invalid(e.step, e.message))?;
    let Plan::Calls { calls } = plan else {
        return Ok(());
    };
    for (index, call) in calls.iter().enumerate() {
        let runs_in = state.registry.spec(&call.command).and_then(|s| s.runs_in);
        if !is_available(state, &call.command, runs_in) {
            return Err(plan_invalid(
                index + 1,
                format!(
                    "La commande « {} » n'est pas disponible : l'extension ne l'a pas annoncée.",
                    call.command
                ),
            ));
        }
    }
    Ok(())
}

/// `plan.propose {request, model?}` : inventaire, composition, vérification ; le plan est gardé.
/// Une question (du modèle ou du garde-fou) est rendue telle quelle (`{"question", "source"}`)
/// et rien n'attend.
pub(super) fn propose(state: &mut State<'_>, params: Option<&Value>) -> Result<Value, RpcError> {
    // Une nouvelle proposition remplace l'ancienne, même si elle échoue (paramètres compris).
    state.pending = None;
    let request = params
        .and_then(|p| p.get("request"))
        .and_then(Value::as_str)
        .ok_or_else(|| invalid_params("request doit être un texte."))?;
    let model = match params.and_then(|p| p.get("model")) {
        None | Some(Value::Null) => None,
        Some(Value::String(name)) => Some(name.as_str()),
        Some(_) => return Err(invalid_params("model doit être un nom de modèle.")),
    };
    let Some(composer) = state.composer else {
        return Err(unavailable());
    };
    let work_dir = state.session.as_ref().map(|s| s.work_dir().to_path_buf());
    let project_dir = state
        .session
        .as_ref()
        .map(|s| s.project_dir().to_path_buf());
    let journal = state.session.as_ref().map(|s| s.journal_path());
    let registry = state.registry;
    // Les commandes que le modèle peut voir : celles de la règle d'AD-7, ni plus ni moins que
    // `verify` en acceptera.
    let available = available_commands(state);
    // L'inventaire lu pour la première composition, gardé pour la redemande élargie : ni second
    // ordre à l'extension, ni autre état du projet entre les deux vues.
    let mut read: Option<Snapshot> = None;
    // La dernière vue montrée au modèle : sa table d'identifiants courts retraduit le plan
    // (ticket 5.19), ses couches réduites décident de la redemande (5.48), ses couches de résultat
    // laissées hors de la vue sont rendues à l'utilisateur (5.33).
    let mut shown: Option<(ModelInventory, ShortIds)> = None;
    // L'inventaire brut, valeurs tronquées comprises : la portée des étapes s'en déduit (ticket 14).
    let mut raw_read: Option<Value> = None;
    let first = {
        let link = state.link.clone();
        let announced = &state.announced;
        let read = &mut read;
        let shown = &mut shown;
        let raw_read = &mut raw_read;
        let mut inventory = || {
            if !announced.contains("project.inventory") {
                return Err(ErrorReport::from(RegistryError::Unavailable(
                    "project.inventory".to_string(),
                )));
            }
            // Directement par le canal, hors `Session` : l'inventaire n'est pas journalisé.
            // Le modèle voit la forme de son entraînement, traduite ici (ticket 5.10, t. 4a),
            // rangée dans un ordre stable aux identifiants courts (ticket 5.19), bornée au budget
            // d'inventaire (ticket 5.18) par paquets (5.19) : les couches de résultat les plus
            // anciennes sortent de sa vue, jamais du projet. Les fichiers sont lus après la
            // réponse de l'extension, au plus près de l'inventaire. Les couches intermédiaires des
            // plans exécutés sortent de sa vue, et les résultats y perdent leurs valeurs (5.22) ; elles
            // sont déduites du journal du projet, relu à chaque proposition, et reconnues par leur
            // fichier : la règle tient après une relance du noyau ou un rejeu (5.34). Au-dessus du
            // seuil, la vue est triée par la demande et le dernier plan exécuté, lu lui aussi dans
            // le journal (5.46, 5.48). Les fichiers de données posés à côté du projet, lus par le
            // noyau, remplissent `unloaded_files` (bug 11).
            let raw = Channel { link: link.clone() }
                .execute("project.inventory", json!({}))
                .map_err(ErrorReport::from)?;
            let now = Snapshot {
                learned: agent_inventory(&raw),
                files: work_dir.as_deref().map(work_files).unwrap_or_default(),
                data: project_dir.as_deref().map(data_files).unwrap_or_default(),
                intermediates: journal
                    .as_deref()
                    .map(|j| intermediate_files(registry, j))
                    .unwrap_or_default(),
                last: journal
                    .as_deref()
                    .map(|j| last_plan(registry, j))
                    .unwrap_or_default(),
            };
            let view = now.view(request, &[]);
            *read = Some(now);
            *raw_read = Some(raw);
            let model_view = view.0.clone();
            *shown = Some(view);
            Ok(model_view)
        };
        composer
            .compose(state.registry, &available, request, model, &mut inventory)
            .map_err(RpcError::business)?
    };
    // Redemande élargie (ticket 5.48, AD-23) : un plan qui fait porter un paramètre de champ sur
    // une couche montrée réduite est recomposé une fois, la même demande avec ces couches
    // détaillées. Ce n'est pas une réparation : le plan rendu est jugé comme le premier, et rien
    // n'est recomposé une seconde fois.
    let wanted = match (&shown, &first) {
        (Some((view, ids)), Plan::Calls { calls }) => {
            reduced_with_fields(&view.inventory, ids, calls)
        }
        _ => Vec::new(),
    };
    let mut plan = first;
    if let (false, Some(now)) = (wanted.is_empty(), read.as_ref()) {
        let shown = &mut shown;
        let mut inventory = || {
            let view = now.view(request, &wanted);
            let model_view = view.0.clone();
            *shown = Some(view);
            Ok(model_view)
        };
        plan = composer
            .compose(state.registry, &available, request, model, &mut inventory)
            .map_err(RpcError::business)?;
    }
    // Garde-fou des fichiers (AD-23, bug 11) sur le plan final, première composition ou
    // redemande : un `layer.add` sur un fichier ni montré au modèle ni écrit dans la demande
    // devient une question `guard`, et rien n'est gardé.
    let shown_inventory = shown.as_ref().map(|(view, _)| &view.inventory);
    plan = guard_files(plan, shown_inventory.unwrap_or(&Value::Null), request);
    let (short_ids, left_out) = match shown {
        Some((view, ids)) => (ids, view.left_out),
        None => (ShortIds::default(), Vec::new()),
    };
    // Un refus ou une question qui cite un identifiant court le montre avec celui de QGIS.
    if let Plan::Refusal { reason } = &plan {
        let reason = short_ids.restore_text(reason);
        return Err(RpcError::coded(
            "agent.refused",
            format!("L'agent ne peut pas répondre à cette demande : {reason}"),
        ));
    }
    // Une question est une réplique, pas un plan : rien n'est gardé, aucun `plan_id`.
    // Sa provenance est toujours explicite : `model`, ou `guard` (AD-23, coordonnées, attributs
    // ou fichiers).
    if let Plan::Question { question, source } = &plan {
        let question = short_ids.restore_text(question);
        let mut answer = json!({"question": question, "source": source.as_str()});
        with_left_out(&mut answer, left_out);
        return Ok(answer);
    }
    // Les identifiants courts du plan redeviennent ceux de QGIS, avant toute vérification : le
    // plan vérifié, gardé, montré et journalisé ne porte que les vrais identifiants.
    if let Plan::Calls { calls } = &mut plan {
        for call in calls {
            short_ids.restore(&mut call.params);
        }
    }
    verify(state, &plan).map_err(RpcError::business)?;
    // Le plan vérifié du modèle, garde-fou d'AD-23 compris, est complété par les conversions de
    // points (amendement d'AD-19, ticket 11.22) si l'extension annonce le geste, puis revérifié :
    // le plan complété est gardé, montré, exécuté et journalisé comme un plan ordinaire.
    if is_available(state, TRANSFORM_POINT, Some(RunsIn::Qgis)) {
        let session = state.session.as_ref();
        // Le système du raster est lu dans l'en-tête du GeoTIFF, par la règle de chemin d'un
        // appel (AD-9, AD-20) ; illisible ou introuvable, il est inconnu et rien n'est ajouté.
        // Un MNT en degrés est inconnu ici (`epsg_of` le refuse) : rien n'est converti à la
        // proposition, le noyau convertit les points à l'exécution, vers le système de calcul qu'il
        // choisit après la reprojection dictée (ticket 33).
        let raster_epsg = |raw: &str| {
            session
                .and_then(|s| s.input_path(raw))
                .and_then(|path| epsg_of(&path).ok())
        };
        plan = complete_conversions(state.registry, plan, &raster_epsg);
        verify(state, &plan).map_err(RpcError::business)?;
    }
    state.next_plan += 1;
    let id = format!("plan-{}", state.next_plan);
    let shown = serde_json::to_value(&plan).expect("un plan se sérialise");
    // Portée de chaque étape (ticket 14) : déduite de l'inventaire déjà lu, sans ordre de plus ;
    // ni gardée avec le plan, ni journalisée. Clé absente quand rien ne se décrit.
    let scope = raw_read
        .as_ref()
        .map(|raw| crate::plan_scope::scope(state.registry, &plan, raw, request))
        .unwrap_or_default();
    state.pending = Some(Pending {
        id: id.clone(),
        plan,
    });
    let mut answer = json!({"plan_id": id, "plan": shown});
    with_left_out(&mut answer, left_out);
    if !scope.is_empty() {
        answer["scope"] = Value::Array(scope);
    }
    Ok(answer)
}

/// Ce que la vue du modèle lit d'un état du projet : l'inventaire dans la forme apprise, les
/// fichiers du dossier de travail, les fichiers de données du dossier du projet (bug 11), les
/// intermédiaires et le dernier plan déduits du journal.
struct Snapshot {
    learned: Value,
    files: Vec<WorkFile>,
    data: Vec<DataFile>,
    intermediates: std::collections::HashSet<String>,
    last: LastPlan,
}

impl Snapshot {
    /// La vue de `request`, `wanted` (identifiants QGIS) détaillées en plus. Les fichiers non
    /// ouverts montrés (`unloaded_files`) sont choisis pour `request` avant la vue, et comptent
    /// donc dans ses budgets.
    fn view(&self, request: &str, wanted: &[String]) -> (ModelInventory, ShortIds) {
        project_view(
            self.learned.clone(),
            &self.data,
            &self.files,
            &self.intermediates,
            &self.last,
            request,
            wanted,
        )
    }
}

/// Les couches montrées réduites (dans `index`, pas dans `layers`) sur lesquelles un appel du plan
/// fait porter un paramètre de champ (`field`, `fields`, ou une clé finie par `_field`), en
/// identifiants QGIS, dans l'ordre du plan, sans doublon. La couche d'un appel est son `layer_id` ;
/// `step:k` et `step:k.layer_id` mènent à celle de l'étape k, dont la sortie porte les champs.
/// Une vue sans `index` n'a aucune couche réduite. Le plan est celui du modèle, aux identifiants
/// courts.
fn reduced_with_fields(
    view: &Value,
    ids: &ShortIds,
    calls: &[crate::plan::PlannedCall],
) -> Vec<String> {
    let listed = |key: &str| -> std::collections::HashSet<&str> {
        view.get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|l| l.get("layer_id").and_then(Value::as_str))
            .collect()
    };
    let (index, detailed) = (listed("index"), listed("layers"));
    // La couche d'entrée de l'étape `step` (à partir de 1), en suivant les `step:k`.
    let layer_of = |step: usize| -> Option<&str> {
        let mut at = step;
        for _ in 0..calls.len() {
            let id = calls
                .get(at.checked_sub(1)?)?
                .params
                .get("layer_id")?
                .as_str()?;
            match id.strip_prefix("step:") {
                Some(rest) => at = rest.split('.').next()?.parse().ok()?,
                None => return Some(id),
            }
        }
        None
    };
    let mut wanted: Vec<String> = Vec::new();
    for (i, call) in calls.iter().enumerate() {
        let has_field = call.params.as_object().is_some_and(|m| {
            m.iter().any(|(k, v)| {
                (k == "field" || k == "fields" || k.ends_with("_field"))
                    && !v.is_null()
                    && v.as_str() != Some("")
            })
        });
        let Some(short) = layer_of(i + 1).filter(|_| has_field) else {
            continue;
        };
        if index.contains(short) && !detailed.contains(short) {
            let mut id = Value::String(short.to_string());
            ids.restore(&mut id);
            if let Some(real) = id.as_str().map(str::to_string) {
                if !wanted.contains(&real) {
                    wanted.push(real);
                }
            }
        }
    }
    wanted
}

/// Ajoute à la réponse de `plan.propose` la clé `left_out` (ticket 5.33), seulement si le budget a
/// retiré au moins une couche : sous le budget, la réponse reste celle d'avant.
fn with_left_out(answer: &mut Value, left_out: Vec<Value>) {
    if !left_out.is_empty() {
        answer["left_out"] = Value::Array(left_out);
    }
}

/// Les fichiers du dossier de travail et de ses dossiers de rejeu (`replay/`, où un rejeu écrit
/// ses résultats, et ses replis `replay-<n>/` quand `replay/` est tenu par QGIS), avec leur
/// date. Un dossier illisible ou absent n'en donne aucun (rien n'est alors reconnu comme
/// résultat, rien n'est retiré) ; un fichier illisible est ignoré.
fn work_files(dir: &Path) -> Vec<WorkFile> {
    let mut files = files_in(dir);
    files.extend(files_in(&dir.join("replay")));
    let fallbacks = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|entry| {
            entry.file_name().to_str().is_some_and(|name| {
                name.strip_prefix("replay-")
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            })
        });
    for entry in fallbacks {
        files.extend(files_in(&entry.path()));
    }
    files
}

/// Les fichiers d'un dossier (sans ses sous-dossiers), avec leur date.
fn files_in(dir: &Path) -> Vec<WorkFile> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let meta = entry.metadata().ok().filter(|m| m.is_file())?;
            Some(WorkFile {
                name: entry.file_name().into_string().ok()?,
                modified: meta.modified().ok()?,
            })
        })
        .collect()
}

/// `plan.reject {plan_id}` : oublie le plan en attente.
pub(super) fn reject(state: &mut State<'_>, params: Option<&Value>) -> Result<Value, RpcError> {
    let id = plan_id(params)?;
    match state.pending.take() {
        Some(p) if p.id == id => Ok(json!({"plan_id": id, "rejected": true})),
        other => {
            state.pending = other;
            Err(plan_unknown())
        }
    }
}

/// `plan.execute {plan_id}` : la validation de l'utilisateur. Le plan gardé est revérifié,
/// puis exécuté une étape à la fois ; la première erreur ou annulation arrête tout.
pub(super) fn execute(state: &mut State<'_>, params: Option<&Value>) -> Result<Value, RpcError> {
    let id = plan_id(params)?;
    let pending = match state.pending.take() {
        Some(p) if p.id == id => p,
        other => {
            state.pending = other;
            return Err(plan_unknown());
        }
    };
    verify(state, &pending.plan).map_err(RpcError::business)?;
    let Plan::Calls { calls } = &pending.plan else {
        return Err(plan_unknown());
    };
    let mut outputs: Vec<Value> = Vec::new();
    // Ligne du journal de chaque étape déjà exécutée du plan : un raster cité par `step:k` y est
    // journalisé par le repère de cette ligne, jamais par son chemin (amendement d'AD-24).
    let mut journal_steps: Vec<usize> = Vec::new();
    let mut steps = Vec::new();
    for (index, call) in calls.iter().enumerate() {
        let step = index + 1;
        let marked = match state.registry.spec(&call.command) {
            Some(spec) => raster_markers(spec, &call.params, &journal_steps),
            None => call.params.clone(),
        };
        let params = resolve_references(&marked, &outputs, step)
            .map_err(|e| RpcError::business(ErrorReport::from(e)))?;
        let notice = json!({"jsonrpc": "2.0", "method": "plan.step",
            "params": {"plan_id": pending.id, "step": step, "command": call.command}});
        if !state.link.send_or_fail(&notice) {
            return Err(RpcError::business(
                ErrorReport {
                    code: "session.io".to_string(),
                    message: "Le canal est interrompu : l'étape n'est pas lancée.".to_string(),
                    step: None,
                }
                .at_step(step),
            ));
        }
        let session = state.session.as_mut().expect("session vérifiée");
        // La ligne porte sa place dans le plan : le journal suffit à retrouver les couches
        // intermédiaires (`intermediate_files`, ticket 5.34).
        let value = session
            .call_in_plan(&call.command, params, step)
            .map_err(|e| RpcError::business(e.at_step(step)))?;
        // La ligne de la commande elle-même, non celle d'une reprojection dictée avant elle.
        journal_steps.push(session.command_step());
        // Résultat brut, chemins absolus compris, vers l'extension (AD-9, 2026-11-04). Un raster
        // du noyau, lui, est ouvert par l'étape `layer.open_raster` que la session dicte
        // (ticket 4.9), un GeoJSON du noyau par `layer.open_vector` (AD-30). Le journal reste
        // relatif.
        steps.push(json!({"step": step, "command": call.command, "result": value.clone()}));
        outputs.push(value);
    }
    Ok(json!({"plan_id": pending.id, "steps": steps}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_files_include_the_replay_folder() {
        let dir = std::env::temp_dir().join(format!("cassini-work-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // Dossier absent : aucun fichier.
        assert!(work_files(&dir).is_empty());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("3-analysis.buffer.gpkg"), b"x").unwrap();
        // Sans `replay/` : les fichiers du dossier de travail seuls.
        let names = |d: &Path| {
            let mut n: Vec<String> = work_files(d).into_iter().map(|f| f.name).collect();
            n.sort();
            n
        };
        assert_eq!(names(&dir), ["3-analysis.buffer.gpkg"]);
        std::fs::create_dir_all(dir.join("replay")).unwrap();
        std::fs::write(dir.join("replay").join("1-analysis.intersect.gpkg"), b"x").unwrap();
        assert_eq!(
            names(&dir),
            ["1-analysis.intersect.gpkg", "3-analysis.buffer.gpkg"]
        );
        // Repli d'un rejeu dont `replay/` était tenu ; un dossier au nom voisin est ignoré.
        std::fs::create_dir_all(dir.join("replay-2")).unwrap();
        std::fs::write(dir.join("replay-2").join("2-analysis.buffer.gpkg"), b"x").unwrap();
        std::fs::create_dir_all(dir.join("replay-x")).unwrap();
        std::fs::write(dir.join("replay-x").join("9-autre.gpkg"), b"x").unwrap();
        assert_eq!(
            names(&dir),
            [
                "1-analysis.intersect.gpkg",
                "2-analysis.buffer.gpkg",
                "3-analysis.buffer.gpkg"
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn without_journal_the_view_of_the_channel_is_the_fresh_view() {
        // Bug 18 : sans fichier de travail, sans intermédiaire, sans dernier plan, la vue du canal
        // est celle de `cassini plan` et du banc (`fresh_view`), et le garde-fou y rend le même
        // plan.
        let raw = json!({"project_name": "p", "project_crs": "EPSG:2154", "layers": [
            {"layer_id": "communes_0b8f3a2c_1111_2222_3333_444455556666", "name": "communes",
             "source": "communes.gpkg", "crs": "EPSG:2154", "kind": "vector",
             "geometry": "MultiPolygon", "feature_count": 3, "fields": []}
        ]});
        let file = |path: &str, kind: &'static str| DataFile {
            path: path.to_string(),
            kind,
        };
        let data = vec![
            file("communes.gpkg", "vector"),
            file("a/autre.gpkg", "vector"),
            file("b/bis.gpkg", "vector"),
            file("c/cours.gpkg", "vector"),
            file("d/dem.tif", "raster"),
            file("e/eaux.gpkg", "vector"),
            file("limites/cantons.geojson", "vector"),
        ];
        let snapshot = Snapshot {
            learned: agent_inventory(&raw),
            files: Vec::new(),
            data: data.clone(),
            intermediates: std::collections::HashSet::new(),
            last: LastPlan::default(),
        };
        let request = "Ouvre les limites des cantons";
        let channel = snapshot.view(request, &[]);
        let fresh = crate::agent_inventory::fresh_view(agent_inventory(&raw), &data, request);
        assert_eq!(channel, fresh);
        assert_eq!(
            channel.0.inventory["unloaded_files"][0]["path"],
            "limites/cantons.geojson"
        );
        let add = |path: &str| -> Plan {
            serde_json::from_value(json!({"kind": "calls", "calls": [
                {"command": "layer.add", "params": {"path": path}}]}))
            .unwrap()
        };
        for path in ["limites/cantons.geojson", "inconnu.gpkg", "e/eaux.gpkg"] {
            let a = guard_files(add(path), &channel.0.inventory, request);
            let b = guard_files(add(path), &fresh.0.inventory, request);
            assert_eq!(a, b, "{path}");
        }
        // Le fichier montré passe, l'inventé devient une question du garde-fou.
        assert_eq!(
            guard_files(add("limites/cantons.geojson"), &fresh.0.inventory, request),
            add("limites/cantons.geojson")
        );
        assert!(matches!(
            guard_files(add("inconnu.gpkg"), &fresh.0.inventory, request),
            Plan::Question {
                source: crate::plan::QuestionSource::Guard,
                ..
            }
        ));
    }
}

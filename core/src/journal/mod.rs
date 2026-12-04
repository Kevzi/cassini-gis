//! Journal en écriture : une session par projet, ajout seul, verrou exclusif
//! (AD-9, AD-10, AD-11).
//!
//! Une `Session` s'ouvre sur un fichier de projet. Elle crée le dossier de travail
//! `<projet sans extension>.cassini/` à côté du projet, prend un verrou exclusif
//! sur `journal.lock`, puis exécute chaque commande par le `Router` et ajoute une
//! ligne JSON à `journal.jsonl`. Sans le verrou, la session est en lecture seule :
//! rien n'est exécuté ni écrit.
//!
//! Le verrou est un fichier distinct du journal, pour que le journal reste lisible
//! par une session en lecture seule, y compris sous Windows, où un verrou pris sur
//! un fichier en interdit la lecture aux autres.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::{json, Map, Value};

mod canonical;
mod chain;
mod history;
mod paths;
mod replay;
mod summary;
#[cfg(test)]
mod tests;

pub use canonical::{canonical, registry_version};
use chain::{sha256_hex, verify_chain_bytes, written_lines, CHAIN_KEY, CHAIN_VERSION, PREV_KEY};
pub use chain::{verify_chain, ChainBreak, ChainState};
use history::{current_plan, earlier_plan_lines, journal_ids, output_file, reference_file};
pub(crate) use history::{history_of, output_family};
pub use history::{intermediate_files, last_plan};
/// Chemins sous le dossier de travail rendus relatifs (aussi pour la réponse de `plan.execute`).
pub(crate) use paths::relativize;
use paths::{normalize, posix, relative_to};
use replay::*;
pub use replay::{Replay, ReplayReport};
#[cfg(test)]
use summary::same_result;
use summary::{compare_result, kept_warnings, summarize, warnings_of, Sameness};

use crate::commands::layer_open_raster::OPEN_RASTER;
use crate::commands::layer_open_vector::OPEN_VECTOR;
use crate::commands::layer_set_style::SET_STYLE;
use crate::commands::raster_reproject_work::REPROJECT_WORK;
use crate::error::ErrorReport;
use crate::exec::{Executor, PlacedLayer, Router};
use crate::geojson::VECTOR_EXTENSIONS;
use crate::plan_completion::TRANSFORM_POINT;
use crate::raster_path::RASTER_EXTENSIONS;
use crate::registry::{
    Registry, RegistryError, INVENTORY, LAYER_NAME_FIELD, LAYER_STYLE_FIELD, ORDERS_FIELD,
    PROTOCOL_VERSION,
};
use crate::style::spec::RESULT_RAMP_KIND;

/// Nom du journal, dans le dossier de travail.
const JOURNAL_FILE: &str = "journal.jsonl";
/// Nom du verrou, dans le dossier de travail.
const LOCK_FILE: &str = "journal.lock";

/// Mode d'une session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// La session tient le verrou : elle exécute et journalise.
    Write,
    /// Une autre session tient le verrou : rien n'est exécuté ni écrit.
    ReadOnly,
}

/// Erreur propre au journal, avec un code stable `journal.cause`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JournalError {
    /// La session est en lecture seule.
    ReadOnly,
    /// Un fichier ne peut pas être désigné par un chemin relatif au projet.
    PathUnrepresentable,
    /// Le dossier de travail ou le journal n'est pas accessible. Le détail ne
    /// porte jamais de chemin (AD-9).
    Io(String),
    /// Le projet n'a pas de journal (dossier absent ou journal vide).
    NoJournal,
    /// Un repère `out:<k>.<n>` ne désigne aucune sortie d'une étape précédente.
    BadReference(String),
    /// Le rejeu ne redonne pas ce que le journal a gardé, à l'étape `step`.
    Diverged { step: usize, why: String },
    /// Une ligne du journal est illisible (JSON invalide ou sans `id`) : `step`
    /// est son rang parmi les lignes écrites, à partir de 1.
    UnreadableLine { step: usize },
    /// Aucun dossier de sortie du rejeu n'a pu être vidé : un fichier d'un rejeu
    /// précédent est encore tenu. Porte son chemin relatif au dossier de travail,
    /// en écriture POSIX (AD-9).
    OutputLocked(String),
}

impl JournalError {
    /// Code stable, destiné aux machines.
    pub fn code(&self) -> &'static str {
        match self {
            JournalError::ReadOnly => "journal.read_only",
            JournalError::PathUnrepresentable => "journal.path_unrepresentable",
            JournalError::Io(_) => "journal.io",
            JournalError::NoJournal => "replay.no_journal",
            JournalError::BadReference(_) => "replay.bad_reference",
            JournalError::Diverged { .. } => "replay.diverged",
            JournalError::UnreadableLine { .. } => "replay.unreadable_line",
            JournalError::OutputLocked(_) => "replay.output_locked",
        }
    }
}

impl fmt::Display for JournalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JournalError::ReadOnly => write!(
                f,
                "Le journal de ce projet est tenu par une autre session : cette session est en lecture seule, rien n'est exécuté ni écrit."
            ),
            JournalError::PathUnrepresentable => write!(
                f,
                "Un fichier est hors du projet et ne peut pas être désigné par un chemin relatif au projet (autre disque ?)."
            ),
            JournalError::Io(why) => write!(
                f,
                "Le dossier de travail ou le journal n'est pas accessible (détail technique : {why})."
            ),
            JournalError::NoJournal => write!(f, "Ce projet n'a pas de journal à rejouer."),
            JournalError::BadReference(r) => write!(
                f,
                "Le repère « {r} » ne désigne aucune sortie d'une étape précédente."
            ),
            JournalError::Diverged { step, why } => write!(
                f,
                "Le rejeu diverge du journal à l'étape {step} : {why}."
            ),
            JournalError::UnreadableLine { step } => write!(
                f,
                "La ligne du journal à l'étape {step} est illisible : le journal ne peut pas être rejoué."
            ),
            JournalError::OutputLocked(file) => write!(
                f,
                "Le rejeu ne trouve aucun dossier de sortie vide : le fichier « {file} » d'un rejeu précédent est encore tenu (par QGIS ?). Fermez les couches du rejeu précédent ou rouvrez le projet, puis relancez."
            ),
        }
    }
}

impl std::error::Error for JournalError {}

fn io_error(e: std::io::Error) -> JournalError {
    JournalError::Io(e.kind().to_string())
}

/// Une session de journalisation sur un projet.
pub struct Session<'a> {
    registry: &'a Registry,
    router: Router<'a>,
    project_dir: PathBuf,
    work_dir: PathBuf,
    mode: Mode,
    /// Tient le verrou tant que la session vit ; fermé, il est libéré.
    _lock: File,
    next_step: usize,
    registry_version: String,
    /// Vrai si l'exécutant QGIS annonce `layer.open_raster` : la session la dicte alors après
    /// chaque étape du noyau qui écrit un raster (ticket 4.9). Faux sans QGIS (CLI, MCP autonome).
    opens_rasters: bool,
    /// Vrai si l'exécutant QGIS annonce `layer.open_vector` : la session la dicte alors après
    /// chaque étape du noyau qui écrit un GeoJSON (AD-30, ticket 11.8).
    opens_vectors: bool,
    /// Commandes que l'exécutant QGIS annonce. Une commande qui lit l'inventaire ou dicte des
    /// ordres (`CommandSpec::required_gestures`) n'est exécutée que si tous ses gestes y sont
    /// (entrée 11.20) ; sinon `style.unavailable`, sans rien écrire. Vide sans QGIS.
    gestures: HashSet<String>,
    /// Formes de `StyleSpec` que l'extension annonce savoir appliquer (`style_kinds` de
    /// `session.hello`). Le style d'un raster de résultat n'est dicté que si `result_ramp` y est
    /// (décision du propriétaire, 2026-11-09). Vide sans QGIS ou pour une extension plus ancienne.
    style_kinds: HashSet<String>,
    /// Version de QGIS annoncée à `session.hello` (`qgis_version`), journalisée sous
    /// `versions.qgis` d'une commande déléguée (AD-25, AD-11). `None` sans QGIS ou pour une
    /// extension plus ancienne.
    qgis_version: Option<String>,
    /// Version de chaîne de chaque commande déléguée annoncée (`chain_versions`), journalisée sous
    /// `versions.chain` (AD-25, AD-11).
    chain_versions: BTreeMap<String, u64>,
    /// Ordres que la dernière étape demande de dicter juste après sa ligne (amendement d'AD-30).
    pending_orders: Vec<(String, Value)>,
    /// Ligne du journal où la session a commencé le plan en cours (sa première étape, même
    /// refusée sans ligne) ; `None` hors plan. Borne les lignes lues pour `focus` (entrée 7.9).
    plan_start: Option<usize>,
    /// Ligne du journal de la commande demandée par le dernier appel, après une éventuelle
    /// reprojection dictée avant elle (ticket 33).
    command_step: usize,
    /// Inventaire déjà lu pour l'étape en cours (système de calcul, mise en forme) : le nom de la
    /// couche posée le reprend au lieu de le relire (bogue 12). Vidé au début de chaque étape.
    step_inventory: std::cell::RefCell<Option<Value>>,
}

impl<'a> Session<'a> {
    /// Ouvre une session sur le fichier de projet `project` (qui peut ne pas
    /// exister encore, son dossier doit exister). Crée le dossier de travail,
    /// prend le verrou ; si un autre le tient, la session est en lecture seule.
    pub fn open(registry: &'a Registry, project: &Path) -> Result<Self, JournalError> {
        let (project_dir, work_dir) = locate(project)?;
        if !project_dir.is_dir() {
            return Err(JournalError::Io("NotFound".to_string()));
        }
        fs::create_dir_all(&work_dir).map_err(io_error)?;

        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(work_dir.join(LOCK_FILE))
            .map_err(io_error)?;
        let mode = match lock.try_lock() {
            Ok(()) => Mode::Write,
            Err(TryLockError::WouldBlock) => Mode::ReadOnly,
            Err(TryLockError::Error(e)) => return Err(io_error(e)),
        };
        let next_step = match mode {
            Mode::Write => count_lines(&work_dir.join(JOURNAL_FILE))? + 1,
            Mode::ReadOnly => 1,
        };
        Ok(Session {
            registry,
            router: Router::new(registry),
            project_dir,
            work_dir,
            mode,
            _lock: lock,
            next_step,
            registry_version: registry_version(registry),
            opens_rasters: false,
            opens_vectors: false,
            gestures: HashSet::new(),
            style_kinds: HashSet::new(),
            qgis_version: None,
            chain_versions: BTreeMap::new(),
            pending_orders: Vec::new(),
            plan_start: None,
            command_step: 0,
            step_inventory: std::cell::RefCell::new(None),
        })
    }

    /// Branche un exécutant QGIS à la place du bouchon.
    pub fn with_qgis(self, qgis: impl Executor + 'a) -> Self {
        Session {
            router: self.router.with_qgis(qgis),
            ..self
        }
    }

    /// Dit si l'exécutant QGIS sait ouvrir un raster du noyau (`layer.open_raster` annoncée) :
    /// la session dicte alors cette ouverture après chaque sortie raster (ticket 4.9).
    pub fn with_raster_opening(self, announced: bool) -> Self {
        Session {
            opens_rasters: announced,
            ..self
        }
    }

    /// Dit si l'exécutant QGIS sait ouvrir un GeoJSON du noyau (`layer.open_vector` annoncée) :
    /// la session dicte alors cette ouverture après chaque sortie vecteur (AD-30, ticket 11.8).
    pub fn with_vector_opening(self, announced: bool) -> Self {
        Session {
            opens_vectors: announced,
            ..self
        }
    }

    /// Dit quelles commandes l'exécutant QGIS annonce : une mise en forme (`map.topographic_style`,
    /// `map.graduated_style`) n'est exécutée que si tous ses gestes y sont (entrée 11.20).
    pub fn with_gestures<I: IntoIterator<Item = String>>(self, announced: I) -> Self {
        Session {
            gestures: announced.into_iter().collect(),
            ..self
        }
    }

    /// Dit quelles formes de `StyleSpec` l'extension sait appliquer (`style_kinds` de
    /// `session.hello`) : le style d'un raster de résultat demande `result_ramp`.
    pub fn with_style_kinds<I: IntoIterator<Item = String>>(self, announced: I) -> Self {
        Session {
            style_kinds: announced.into_iter().collect(),
            ..self
        }
    }

    /// Dit quelle version de QGIS et quelles versions de chaîne l'extension annonce
    /// (`qgis_version`, `chain_versions` de `session.hello`) : une commande déléguée les journalise
    /// sous `versions.qgis` et `versions.chain` (AD-25, AD-11).
    pub fn with_versions(
        self,
        qgis_version: Option<String>,
        chain_versions: BTreeMap<String, u64>,
    ) -> Self {
        Session {
            qgis_version,
            chain_versions,
            ..self
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Ligne du journal de la commande du dernier appel (et non de la reprojection dictée avant
    /// elle) : celle qu'un repère `out:<k>.<n>` d'un plan doit désigner.
    pub fn command_step(&self) -> usize {
        self.command_step
    }

    /// Numéro de la prochaine étape qui sera journalisée (à partir de 1).
    pub fn next_step(&self) -> usize {
        self.next_step
    }

    /// Dossier du fichier de projet (chemin absolu du poste : jamais journalisé ni montré).
    pub fn project_dir(&self) -> &Path {
        &self.project_dir
    }

    /// Le dossier de travail (AD-10).
    pub fn work_dir(&self) -> &Path {
        &self.work_dir
    }

    /// Le fichier du journal.
    pub fn journal_path(&self) -> PathBuf {
        self.work_dir.join(JOURNAL_FILE)
    }

    /// Chemin absolu d'un fichier d'entrée `raw` tel qu'un appel le résoudrait : relatif au
    /// dossier du projet, ou absolu (AD-9). Lecture seule, rien n'est journalisé (ticket 11.22).
    /// `None` si le chemin ne se représente pas depuis le projet.
    pub fn input_path(&self, raw: &str) -> Option<PathBuf> {
        let resolver = Resolver {
            registry: self.registry,
            project_dir: &self.project_dir,
            out_dir: &self.work_dir,
        };
        resolver
            .resolve_path(raw)
            .ok()
            .map(|(_, absolute, _)| absolute)
    }

    /// Les `limit` dernières étapes du journal, pour que le panneau les montre à la réouverture
    /// du projet : chacune réduite à son numéro, sa commande, ses paramètres (résumés au-delà de
    /// 200 octets), son issue (`result`, `error` ou `cancelled`) et, s'il y a lieu, `origin`,
    /// `plan_step`, `layer_id` et `at` (date de l'étape, en ms depuis 1970). Une ligne
    /// illisible est sautée ; un journal absent ou illisible rend une liste vide.
    pub fn history(&self, limit: usize) -> Vec<Value> {
        history_of(&self.journal_path(), limit)
    }

    /// Exécute une commande par le routeur et journalise l'étape.
    ///
    /// Une commande refusée avant exécution (id inconnu, paramètres invalides,
    /// chemin non représentable) n'écrit rien. Une session en lecture seule
    /// répond `journal.read_only` sans rien exécuter.
    pub fn call(&mut self, id: &str, params: Value) -> Result<Value, ErrorReport> {
        self.call_from(id, params, None)
    }

    /// Comme `call`, en notant l'origine de l'étape (`"origin"`, par exemple `external` pour un
    /// appel d'une IA externe, AD-29). Le rejeu l'ignore : il ne lit que des clés nommées.
    pub fn call_from(
        &mut self,
        id: &str,
        params: Value,
        origin: Option<&str>,
    ) -> Result<Value, ErrorReport> {
        self.call_logged(id, params, origin, None)
    }

    /// Comme `call`, pour l'étape `plan_step` (à partir de 1) d'un plan exécuté : la ligne porte
    /// la clé `"plan_step"` (AD-11, ticket 5.34), d'où le noyau déduit les couches intermédiaires.
    /// Le rejeu l'ignore.
    pub fn call_in_plan(
        &mut self,
        id: &str,
        params: Value,
        plan_step: usize,
    ) -> Result<Value, ErrorReport> {
        self.call_logged(id, params, None, Some(plan_step))
    }

    /// Exécute et journalise l'étape, puis, si elle a écrit un raster ou un GeoJSON, dicte son
    /// ouverture.
    ///
    /// Une commande du noyau dont la sortie est un GeoTIFF est suivie, quand l'extension annonce
    /// `layer.open_raster`, d'une étape `layer.open_raster {path: "out:<k>.<n>"}` par sortie, de
    /// même `origin` et de même `plan_step` (ticket 4.9) ; une sortie GeoJSON l'est de même par
    /// `layer.open_vector`, si l'extension l'annonce (AD-30, ticket 11.8). La sortie entre au
    /// projet par une étape journalisée, avec son `layer_id`, que le rejeu rejoue et sait laisser
    /// hors de la carte. Une ouverture en échec est l'erreur de l'appel, nommée (AD-21). Un
    /// raster ouvert d'une commande qui déclare son style (`CommandSpec::result_style`) est suivi,
    /// si l'extension annonce `layer.set_style`, d'une étape `layer.set_style` sur la couche
    /// ouverte, au style composé par le noyau (bogue du fond noir, 2026-11-09). Le résultat rendu
    /// est celui de l'étape demandée.
    fn call_logged(
        &mut self,
        id: &str,
        params: Value,
        origin: Option<&str>,
        plan_step: Option<usize>,
    ) -> Result<Value, ErrorReport> {
        let step = self.next_step;
        // Un plan commence à sa première étape ; un appel hors plan n'appartient à aucun.
        match plan_step {
            Some(1) => self.plan_start = Some(step),
            None => self.plan_start = None,
            Some(_) => {}
        }
        // Un MNT en degrés est reprojeté avant la commande, par un ordre que le noyau dicte
        // (ticket 33) : l'étape de la commande est alors celle qui suit cette ligne.
        let mut params = params;
        self.dictate_reprojection(id, &mut params, origin, plan_step)?;
        let step = self.next_step;
        self.command_step = step;
        let value = self.call_step(id, params, origin, plan_step)?;
        // Les ordres que l'étape demande (`layer.set_style`, puis `layer.arrange`) : chacun une
        // étape du journal, dans l'ordre, juste après sa ligne ; le premier refus arrête la suite
        // et devient l'erreur de l'appel (amendement d'AD-30, entrée 11.20).
        for (command, order) in std::mem::take(&mut self.pending_orders) {
            self.call_step(&command, order, origin, plan_step)?;
        }
        if let Some(opener) = self.opener_of(id) {
            let style = self.result_style_of(id, opener, &value)?;
            for path in self.outputs_written(id, step) {
                let opened = self.call_step(opener, json!({ "path": path }), origin, plan_step)?;
                // Le style du raster de résultat, juste après son ouverture, sur la couche
                // qu'elle rend : un refus est l'erreur de l'appel, comme un ordre de mise en
                // forme (bogue du fond noir, 2026-11-09).
                if let (Some(style), Some(layer_id)) =
                    (&style, opened.get("layer_id").and_then(Value::as_str))
                {
                    let order = json!({ "layer_id": layer_id, "style": style });
                    self.call_step(SET_STYLE, order, origin, plan_step)?;
                }
            }
        }
        Ok(value)
    }

    /// Complète un carroyage `mgrs` du paramètre `name` : ôte `epsg` et `squares` de
    /// l'appelant, lit l'inventaire auprès de QGIS et y pose la zone UTM et les carrés de
    /// 100 km de l'emprise du projet. Sans emprise lisible, `layout.no_extent`, avant tout ordre
    /// d'export et sans ligne au journal. Les autres formes de carroyage ne lisent rien.
    fn fill_mgrs_grid(&self, id: &str, params: &mut Value, name: &str) -> Result<(), ErrorReport> {
        let Some(grid) = params.get_mut(name).and_then(Value::as_object_mut) else {
            return Ok(());
        };
        if grid.get("kind").and_then(Value::as_str) != Some("mgrs") {
            return Ok(());
        }
        grid.remove("epsg");
        grid.remove("squares");
        // Des paramètres invalides (intervalle hors liste, champ en trop) sont refusés tels quels,
        // avant toute lecture auprès de QGIS.
        self.registry.validate_params(id, params)?;
        let inventory = self.router.call(INVENTORY, json!({}))?;
        let (epsg, squares) = crate::commands::layout_export_pdf::mgrs_grid_of(&inventory)
            .ok_or_else(|| RegistryError::Delegated {
                code: "layout.no_extent".into(),
                message: "Le projet n'a pas d'emprise lisible en degrés (couches vides, ou plus \
                          de deux fuseaux UTM) : aucun carroyage MGRS ne peut être posé."
                    .into(),
            })?;
        if let Some(grid) = params.get_mut(name).and_then(Value::as_object_mut) {
            grid.insert("epsg".into(), json!(epsg));
            grid.insert("squares".into(), json!(squares));
        }
        Ok(())
    }

    /// Écrit le contrat de réseau résolu (`NetworkOptions::resolve`) dans le paramètre `name`,
    /// d'après le mode lu dans `mode`. Idempotent : le rejeu relit un contrat déjà résolu.
    fn fill_network(
        &self,
        id: &str,
        params: &mut Value,
        name: &str,
        mode: &str,
    ) -> Result<(), ErrorReport> {
        self.registry.validate_params(id, params)?;
        resolve_network(params, name, mode);
        Ok(())
    }

    /// Remplit le paramètre `name` du système de calcul en mètres de la couche que désigne le
    /// paramètre `layer` (`crate::work_crs`). Des paramètres invalides sont refusés tels quels,
    /// avant toute lecture auprès de QGIS. Sans QGIS : `registry.unavailable`, qui nomme la
    /// commande, comme avant. Aucun système en mètres : `analysis.crs_not_metric`, avant tout
    /// ordre et sans ligne au journal. Une couche en mètres ne remplit rien : le geste fait le
    /// tampon seul (amendement RA06). Une couche absente de l'inventaire non plus : le geste
    /// répond `layer.not_found`.
    fn fill_work_crs(
        &self,
        id: &str,
        params: &mut Value,
        name: &str,
        layer: &str,
    ) -> Result<(), ErrorReport> {
        self.registry.validate_params(id, params)?;
        let Some(layer_id) = params.get(layer).and_then(Value::as_str) else {
            return Ok(());
        };
        // Une lecture ratée est l'échec de la commande, qu'elle nomme : son code est gardé, son
        // message dit que l'inventaire n'a pas pu être lu avant elle.
        let inventory = self
            .router
            .call(INVENTORY, json!({}))
            .map_err(|e| match e {
                RegistryError::Unavailable(_) => RegistryError::Unavailable(id.to_string()),
                RegistryError::Cancelled(_) => RegistryError::Cancelled(id.to_string()),
                other => RegistryError::Delegated {
                    code: other.code().to_string(),
                    message: format!(
                        "La commande « {id} » n'est pas lancée : l'inventaire du projet n'a pas pu \
                         être lu pour choisir son système de calcul ({other})"
                    ),
                },
            })?;
        *self.step_inventory.borrow_mut() = Some(inventory.clone());
        if let Some(code) = crate::work_crs::work_epsg(&inventory, layer_id)? {
            if let Value::Object(map) = params {
                map.insert(name.to_string(), json!(code));
            }
        }
        Ok(())
    }

    /// Lit l'inventaire du projet auprès de QGIS pour la commande `id`, hors du journal : une
    /// lecture ratée est l'échec de la commande, nommée, avec le code de l'extension gardé.
    fn read_inventory_for(&self, id: &str, why: &str) -> Result<Value, ErrorReport> {
        self.router
            .call(INVENTORY, json!({}))
            .map_err(|e| match e {
                RegistryError::Unavailable(_) => RegistryError::Unavailable(id.to_string()),
                RegistryError::Cancelled(_) => RegistryError::Cancelled(id.to_string()),
                other => RegistryError::Delegated {
                    code: other.code().to_string(),
                    message: format!(
                        "La commande « {id} » n'est pas lancée : l'inventaire du projet n'a pas pu \
                         être lu pour {why} ({other})"
                    ),
                },
            })
            .map_err(ErrorReport::from)
    }

    /// Commande de terrain dont le MNT est désigné par chemin (`work_crs_param` sur un
    /// `RasterPath`, ticket 33) : le noyau ôte `work_epsg` de l'appelant, lit le système du MNT
    /// dans son en-tête, et si le MNT est en degrés dicte `raster.reproject_work` **avant** la
    /// commande, vers le système en mètres de `crate::work_crs::work_epsg_for_dem`. La commande
    /// reçoit alors ce code et lit la sortie de la reprojection, désignée par `out:<k>.1` : le
    /// journal garde les deux lignes, que le rejeu rejoue sans rien recalculer (AD-11).
    ///
    /// Rien n'est dicté, et la commande répond comme avant (`dem.not_projected` pour un MNT en
    /// degrés) : quand le MNT est en mètres (résultat inchangé, amendement RA06), quand il est
    /// illisible (la commande en dit la raison), quand l'extension n'annonce pas
    /// `raster.reproject_work`, ou sans QGIS. Aucun système en mètres trouvable :
    /// `dem.not_projected` qui dit pourquoi, avant tout ordre et sans ligne au journal.
    fn dictate_reprojection(
        &mut self,
        id: &str,
        params: &mut Value,
        origin: Option<&str>,
        plan_step: Option<usize>,
    ) -> Result<(), ErrorReport> {
        let Some(spec) = self.registry.spec(id) else {
            return Ok(());
        };
        let Some((name, target)) = spec
            .work_crs_param
            .as_ref()
            .filter(|_| spec.work_crs_on_raster())
        else {
            return Ok(());
        };
        let (name, target) = (name.clone(), target.clone());
        // Le système de calcul n'est jamais celui de l'appelant : le noyau le choisit.
        let Value::Object(map) = params else {
            return Ok(());
        };
        map.remove(&name);
        if self.mode == Mode::ReadOnly {
            return Ok(());
        }
        // Des paramètres invalides sont refusés tels quels, avant toute lecture.
        self.registry.validate_params(id, params)?;
        let Some(raw) = params
            .get(&target)
            .and_then(Value::as_str)
            .map(str::to_owned)
        else {
            return Ok(());
        };
        let prior = journal_ids(&self.journal_path());
        let resolver = Resolver {
            registry: self.registry,
            project_dir: &self.project_dir,
            out_dir: &self.work_dir,
        };
        let path = if raw.starts_with("out:") {
            resolver.resolve_reference(&raw, &prior)
        } else {
            resolver.resolve_path(&raw).map(|(_, absolute, _)| absolute)
        };
        // Un chemin ou un fichier illisible : la commande en donne elle-même la raison.
        let Ok(Ok(dem_crs)) = path.map(|p| crate::dem::crs_of(&p)) else {
            return Ok(());
        };
        if !matches!(dem_crs, crate::dem::DemCrs::Degrees { .. })
            || !self.gestures.contains(REPROJECT_WORK)
            || self.registry.spec(REPROJECT_WORK).is_none()
        {
            return Ok(());
        }
        let inventory = self.read_inventory_for(id, "choisir le système de calcul du MNT")?;
        let label = Path::new(&raw)
            .file_name()
            .map_or_else(|| raw.clone(), |n| n.to_string_lossy().into_owned());
        let Some(code) = crate::work_crs::work_epsg_for_dem(&dem_crs, &label, &inventory)? else {
            return Ok(());
        };
        // Les points littéraux dans un autre système que `code` (un observateur WGS84 sur un MNT
        // en degrés) sont convertis après la reprojection ; sans le geste, la commande répond
        // comme avant et rien n'est dicté.
        let foreign = crate::plan_completion::foreign_points(self.registry, id, params, code);
        if !foreign.is_empty()
            && (!self.gestures.contains(TRANSFORM_POINT)
                || self.registry.spec(TRANSFORM_POINT).is_none())
        {
            return Ok(());
        }
        let resampling = crate::commands::raster_reproject_work::resampling_for(id);
        let order = json!({ "raster": raw, "work_epsg": code, "resampling": resampling });
        self.call_step(REPROJECT_WORK, order, origin, plan_step)?;
        // `call_step` a écrit la ligne de la reprojection, réussie : c'est l'étape qui précède.
        let reprojected = self.next_step - 1;
        if let Value::Object(map) = params {
            map.insert(target, json!(format!("out:{reprojected}.1")));
            map.insert(name, json!(code));
        }
        // Une conversion par point, dans l'ordre des paramètres, juste après la reprojection :
        // chacune une ligne du journal, que le rejeu rejoue ; la commande reçoit le point converti.
        for site in foreign {
            let order = json!({ "point": site.point, "target_epsg": code });
            let result = self.call_step(TRANSFORM_POINT, order, origin, plan_step)?;
            let converted = result
                .get("point")
                .filter(|p| p.get("epsg").and_then(Value::as_u64) == Some(u64::from(code)))
                .cloned()
                .ok_or_else(|| RegistryError::Delegated {
                    code: "data.transform_failed".to_string(),
                    message: format!(
                        "La conversion d'un point n'a pas rendu un point en EPSG:{code} : la \
                         commande « {id} » n'est pas lancée."
                    ),
                })?;
            if let Some(slot) = params.get_mut(site.param.as_str()) {
                match site.index {
                    None => *slot = converted,
                    Some(i) => slot[i] = converted,
                }
            }
        }
        Ok(())
    }

    /// Remplit le paramètre `name` de mise en évidence du résultat d'un plan (`crate::focus`)
    /// pour un export lancé à l'étape `plan_step` d'un plan, d'après les lignes du plan en cours
    /// au journal. Rien hors plan, à la première étape d'un plan, ni pour un plan qui n'a produit
    /// aucune couche : l'export garde son comportement d'avant. L'inventaire n'est lu auprès de
    /// QGIS, hors du journal, que s'il y a plusieurs résultats à nommer ; une lecture ratée est
    /// l'échec de l'export, nommé, sans ligne au journal.
    fn fill_focus(
        &self,
        id: &str,
        params: &mut Value,
        name: &str,
        plan_step: Option<usize>,
    ) -> Result<(), ErrorReport> {
        if plan_step.is_none_or(|n| n <= 1) {
            return Ok(());
        }
        self.registry.validate_params(id, params)?;
        let lines = current_plan(
            self.registry,
            &self.journal_path(),
            plan_step.unwrap_or_default(),
            self.plan_start,
        );
        if lines.is_empty() {
            return Ok(());
        }
        let inventory = if crate::focus::needs_inventory(self.registry, &lines) {
            Some(
                self.router
                    .call(INVENTORY, json!({}))
                    .map_err(|e| match e {
                        RegistryError::Unavailable(_) => RegistryError::Unavailable(id.to_string()),
                        other => RegistryError::Delegated {
                            code: other.code().to_string(),
                            message: format!(
                                "La commande « {id} » n'est pas lancée : l'inventaire du projet n'a \
                                 pas pu être lu pour nommer les résultats du plan ({other})"
                            ),
                        },
                    })?,
            )
        } else {
            None
        };
        let title = params
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if let Some(mut focus) =
            crate::focus::focus_of(self.registry, &lines, title, inventory.as_ref())
        {
            // Les sorties des plans précédents du journal ne se voient pas dans ce PDF ; un retrait
            // fait hors plan ou dans ce plan les écarte.
            let (earlier, mut others) = earlier_plan_lines(&self.journal_path(), self.plan_start);
            others.extend(lines.iter().cloned());
            let outputs = crate::focus::earlier_outputs(self.registry, &earlier, &others);
            crate::focus::merge_hidden(&mut focus.hidden, outputs, &focus.results);
            let value = crate::focus::focus_value(&focus)?;
            if let Value::Object(map) = params {
                map.insert(name.to_string(), value);
            }
        }
        Ok(())
    }

    /// Commande d'ouverture que la session dicte après une étape de `id` : `layer.open_raster`
    /// pour une sortie GeoTIFF, d'une commande du noyau ou d'une commande déléguée qui écrit un
    /// raster (amendement du 2026-11-05 d'AD-24, `data.convert_raster`) ; `layer.open_vector`
    /// pour une sortie GeoJSON d'une commande du noyau seulement (une couche vecteur déléguée
    /// est posée au projet par son geste) ; et si l'extension annonce le geste ; `None` sinon.
    fn opener_of(&self, id: &str) -> Option<&'static str> {
        let spec = self.registry.spec(id)?;
        let core = match spec.runs_in {
            Some(crate::registry::RunsIn::Core) => true,
            Some(crate::registry::RunsIn::Qgis) => false,
            None => return None,
        };
        let ext = spec.output_ext.as_str();
        let opener = if RASTER_EXTENSIONS.contains(&ext) && self.opens_rasters {
            OPEN_RASTER
        } else if core && VECTOR_EXTENSIONS.contains(&ext) && self.opens_vectors {
            OPEN_VECTOR
        } else {
            return None;
        };
        self.registry.spec(opener).map(|_| opener)
    }

    /// Style à dicter après l'ouverture d'un raster de `id` : celui que la commande déclare
    /// (`CommandSpec::result_style`), composé d'après son résultat `value`, si l'ouverture est
    /// celle d'un raster, si l'extension annonce `layer.set_style` et si elle annonce savoir
    /// appliquer la forme `result_ramp` (`style_kinds` de `session.hello`, décision du
    /// propriétaire du 2026-11-09) ; `Ok(None)` sinon, et le raster est ouvert sans style, comme
    /// avant. Un style composé invalide ou non sérialisable est un défaut du noyau, nommé
    /// (`style.invalid`), jamais un style sauté en silence.
    fn result_style_of(
        &self,
        id: &str,
        opener: &str,
        value: &Value,
    ) -> Result<Option<Value>, ErrorReport> {
        let Some(style) = self.registry.spec(id).and_then(|spec| spec.result_style) else {
            return Ok(None);
        };
        if opener != OPEN_RASTER
            || !self.gestures.contains(SET_STYLE)
            || !self.style_kinds.contains(RESULT_RAMP_KIND)
            || self.registry.spec(SET_STYLE).is_none()
        {
            return Ok(None);
        }
        let composed = style.compose(value);
        let core_fault = |why: String| {
            ErrorReport::from(RegistryError::Failed {
                code: crate::style::spec::STYLE_INVALID.to_string(),
                message: format!(
                    "Le noyau a composé un style invalide pour le résultat de « {id} » ({why}) : \
                     le raster n'est pas ouvert."
                ),
            })
        };
        composed.validate().map_err(|e| core_fault(e.message))?;
        serde_json::to_value(&composed)
            .map(Some)
            .map_err(|e| core_fault(e.to_string()))
    }

    /// Repères `out:<step>.<n>` des sorties que l'étape `step` (commande `id`, réussie) a écrites.
    fn outputs_written(&self, id: &str, step: usize) -> Vec<String> {
        let Some(spec) = self.registry.spec(id) else {
            return Vec::new();
        };
        (1..=spec.output_params.len())
            .map(|n| format!("out:{step}.{n}"))
            .collect()
    }

    fn call_step(
        &mut self,
        id: &str,
        params: Value,
        origin: Option<&str>,
        plan_step: Option<usize>,
    ) -> Result<Value, ErrorReport> {
        // Seule l'étape qui vient de réussir peut laisser des ordres à dicter.
        self.pending_orders.clear();
        self.step_inventory.borrow_mut().take();
        if self.mode == Mode::ReadOnly {
            return Err(JournalError::ReadOnly.into());
        }
        let spec = self
            .registry
            .spec(id)
            .ok_or_else(|| crate::registry::RegistryError::UnknownCommand(id.to_string()))?;
        let step = self.next_step;

        // Le journal garde les valeurs relatives ; l'exécutant reçoit des chemins
        // absolus, décidés par le noyau (AD-9, AD-10). Même résolution au rejeu.
        let prior = if spec.path_params.is_empty() {
            Vec::new()
        } else {
            journal_ids(&self.journal_path())
        };
        let resolver = Resolver {
            registry: self.registry,
            project_dir: &self.project_dir,
            out_dir: &self.work_dir,
        };
        // Le paramètre que seul le rejeu remplit n'est jamais celui de l'appelant (ticket 5.36).
        let mut params = params;
        if let Value::Object(map) = &mut params {
            if let Some(name) = &spec.leave_out_param {
                map.remove(name);
            }
            if let Some((name, _)) = &spec.replay_param {
                map.remove(name);
            }
            // L'inventaire n'est jamais celui de l'appelant : le noyau le lit lui-même (11.20).
            if let Some(name) = &spec.inventory_param {
                map.remove(name);
            }
            // Le système de calcul n'est jamais celui de l'appelant : le noyau le choisit (9.16).
            // (Pour un MNT désigné par chemin, `dictate_reprojection` l'a déjà fait, et rempli.)
            if let Some((name, _)) = spec
                .work_crs_param
                .as_ref()
                .filter(|_| !spec.work_crs_on_raster())
            {
                map.remove(name);
            }
            // La mise en évidence du résultat non plus : le noyau la tire du journal (7.9).
            if let Some(name) = &spec.focus_param {
                map.remove(name);
            }
        }
        // Le nom et le style par défaut de la couche posée ne sont jamais ceux de l'appelant : le
        // noyau les compose, hors du journal (bogues 12 et 13, AD-5, AD-10). Donnés, ce sont des
        // paramètres inconnus, refusés sans ligne.
        for field in [LAYER_NAME_FIELD, LAYER_STYLE_FIELD] {
            if params.get(field).is_some() {
                return Err(RegistryError::InvalidParams(format!(
                    "unknown field `{field}`: la couche posée est nommée et stylée par le noyau"
                ))
                .into());
            }
        }
        // Un carroyage MGRS : sa zone et ses carrés de 100 km sont ceux du noyau, d'après
        // l'emprise du projet lue auprès de QGIS, jamais ceux de l'appelant ; ils sont
        // journalisés avec les paramètres, et le rejeu les repasse tels quels (epic 10, entrée 31).
        if let Some(name) = &spec.mgrs_grid_param {
            self.fill_mgrs_grid(id, &mut params, name)?;
        }
        // Une distance en mètres sur une couche en degrés : le noyau choisit le système en mètres
        // du calcul d'après l'inventaire lu auprès de QGIS, hors du journal ; il est journalisé
        // avec les paramètres et le rejeu le relit, sans le recalculer (entrée 9.16, AD-11).
        if let Some((name, layer)) = spec
            .work_crs_param
            .as_ref()
            .filter(|_| !spec.work_crs_on_raster())
        {
            self.fill_work_crs(id, &mut params, name, layer)?;
        }
        // Le contrat de réseau (AD-28) : le noyau écrit les valeurs par défaut (vitesse du mode,
        // tolérance) dans les paramètres, donc dans le journal ; le rejeu les relit telles quelles.
        if let Some((name, mode)) = &spec.network_param {
            self.fill_network(id, &mut params, name, mode)?;
        }
        // Un paramètre facultatif à valeur par défaut du noyau : écrite dans les paramètres, donc
        // au journal, que le rejeu relit tel quel.
        if let Some((name, value)) = &spec.default_param {
            self.registry.validate_params(id, &params)?;
            if let Value::Object(map) = &mut params {
                if map.get(name).is_none_or(Value::is_null) {
                    map.insert(name.clone(), value.clone());
                }
            }
        }
        // Un export lancé dans un plan : le noyau désigne le résultat, le nomme, le met en
        // évidence et cache les couches intermédiaires, d'après les lignes du plan en cours au
        // journal ; journalisé avec les paramètres, relu au rejeu sans recalcul (7.9, AD-11).
        if let Some(name) = &spec.focus_param {
            self.fill_focus(id, &mut params, name, plan_step)?;
        }
        // Une mise en forme sans les gestes qu'elle demande n'est pas exécutée, et rien n'est
        // écrit (AD-25, entrée 11.20).
        let gestures = spec.required_gestures();
        if !gestures.iter().all(|g| self.gestures.contains(*g)) {
            return Err(crate::style::unavailable().into());
        }
        let Resolved {
            logged,
            mut exec,
            inputs,
        } = resolver.resolve_call(id, spec, step, params, &prior)?;
        // L'inventaire est lu auprès de QGIS, hors du journal, juste avant l'exécution. Seul
        // l'ordre de sa légende est gardé, pour le rejeu : le résultat en dépend.
        let mut legend = None;
        if let Some(name) = &spec.inventory_param {
            let inventory = read_inventory(&self.router)?;
            *self.step_inventory.borrow_mut() = Some(inventory.clone());
            legend = Some(legend_of(&inventory));
            if let Value::Object(map) = &mut exec {
                map.insert(name.clone(), inventory);
            }
        }

        // Le nom lisible et le style par défaut de la couche que l'ordre pose, composés par le
        // noyau : champs cachés de l'ordre, jamais journalisés (bogues 12 et 13). Même
        // composition au rejeu.
        let mut placed = PlacedLayer::default();
        if spec.runs_in == Some(crate::registry::RunsIn::Qgis) {
            let journal = self.journal_path();
            let (router, seen) = (&self.router, self.step_inventory.take());
            // Une annulation pendant cette lecture arrête la commande, sans ligne au journal.
            placed = placed_layer_of(
                self.registry,
                id,
                &logged,
                step,
                || journal_lines(&journal),
                || match seen {
                    Some(inventory) => Ok(Some(inventory)),
                    None => naming_inventory(router, id),
                },
            )?;
        }

        let outcome = self.router.call_placing(id, exec, placed);
        // Un résultat de l'extension qui ne suit pas le schéma de sa commande n'est pas une
        // étape : rien n'est écrit, la numérotation ne bouge pas (AD-27).
        if let Err(e) = &outcome {
            if e.code() == crate::registry::BAD_RESULT {
                return Err(ErrorReport::from(e.clone()));
            }
        }
        // Les ordres cachés du résultat sont ôtés avant tout : ils ne sont ni journalisés, ni
        // rendus à l'appelant, mais dictés juste après cette ligne.
        let outcome = outcome.and_then(|value| {
            let (value, orders) = take_orders(spec, value)?;
            self.pending_orders = orders;
            Ok(value)
        });

        let mut line = Map::new();
        line.insert("step".into(), json!(step));
        line.insert("id".into(), json!(id));
        line.insert("params".into(), canonical(&logged));
        line.insert("inputs".into(), Value::Array(inputs));
        // Date et heure de l'étape, en millisecondes depuis 1970 (UTC), pour l'historique du
        // panneau ; le rejeu ne la compare pas.
        if let Ok(now) = std::time::SystemTime::now().duration_since(UNIX_EPOCH) {
            line.insert("at".into(), json!(now.as_millis() as u64));
        }
        if let Some(origin) = origin {
            line.insert("origin".into(), json!(origin));
        }
        if let Some(plan_step) = plan_step {
            line.insert("plan_step".into(), json!(plan_step));
        }
        let cancelled = matches!(outcome, Err(RegistryError::Cancelled(_)));
        match &outcome {
            Ok(value) => {
                // L'id de couche rendu par l'étape : le rejeu le lie à celui qu'il obtient.
                // Une commande du genre `none` (amendement d'AD-24) ne pose aucune couche.
                if let Some(layer_id) = value
                    .get("layer_id")
                    .and_then(Value::as_str)
                    .filter(|_| !spec.output_none)
                {
                    line.insert("layer_id".into(), json!(layer_id));
                }
                line.insert(
                    "result".into(),
                    summarize(&relativize(value, &self.work_dir)),
                );
                // Ce que le rejeu repassera est gardé à part, sous la clé réservée `replay` :
                // un résultat résumé (plus de 200 octets) n'en garderait que taille et empreinte.
                let mut replay = Map::new();
                // Le paramètre que la commande a rempli elle-même (la date d'un azimut magnétique,
                // M4) est gardé de même, que l'appelant l'ait donné ou non.
                for (name, field) in spec.replay_param.iter().chain(&spec.filled_param) {
                    if let Some(kept) = value.get(field) {
                        replay.insert(name.clone(), kept.clone());
                    }
                }
                if let Some(legend) = legend.take() {
                    replay.insert(LEGEND_KEY.into(), legend);
                }
                if !replay.is_empty() {
                    line.insert("replay".into(), Value::Object(replay));
                }
            }
            Err(RegistryError::Cancelled(_)) => {
                line.insert("cancelled".into(), json!(true));
            }
            Err(e) => {
                line.insert("error".into(), json!(e.code()));
            }
        };
        let mut versions = json!({
            "core": crate::VERSION,
            "protocol": PROTOCOL_VERSION,
            "registry": self.registry_version,
        });
        // Une commande déléguée annoncée porte la version de QGIS et celle de sa chaîne : un rejeu
        // sur un autre QGIS peut ainsi s'expliquer (AD-25, AD-11). Absentes si rien n'a été annoncé.
        if spec.runs_in == Some(crate::registry::RunsIn::Qgis) {
            if let Some(qgis) = &self.qgis_version {
                versions["qgis"] = json!(qgis);
            }
            if let Some(chain) = self.chain_versions.get(id) {
                versions["chain"] = json!(chain);
            }
        }
        line.insert("versions".into(), versions);
        if cancelled {
            // Une étape annulée ne laisse pas de sortie partielle derrière elle (AD-12), ni
            // les fichiers compagnons d'un Shapefile.
            let ext = spec.output_ext_for(&logged);
            for name in &spec.output_params {
                let file = output_file(step, id, &spec.output_params, name, ext);
                for written in output_family(&file) {
                    let _ = fs::remove_file(self.work_dir.join(written));
                }
            }
        }
        self.append(line)?;
        self.next_step += 1;
        outcome.map_err(ErrorReport::from)
    }

    /// Ajoute une ligne au journal, en un seul `write`, et la rend durable. La ligne est chaînée à
    /// la précédente : `prev` (SHA-256 des octets exacts de la dernière ligne écrite, sans son
    /// saut de ligne, `null` pour la première) et `chain: 1`. Une ligne ancienne n'est jamais
    /// réécrite, une ligne tronquée non plus : la nouvelle s'y chaîne par ses octets lus.
    fn append(&self, mut line: Map<String, Value>) -> Result<(), JournalError> {
        let path = self.journal_path();
        let mut text = String::new();
        let mut prev = Value::Null;
        if let Ok(existing) = fs::read(&path) {
            // Une fin de ligne manquante (arrêt brutal) ne doit pas coller deux étapes.
            if !existing.is_empty() && !existing.ends_with(b"\n") {
                text.push('\n');
            }
            if let Some(last) = written_lines(&existing).last() {
                prev = json!(sha256_hex(last));
            }
        }
        line.insert(PREV_KEY.into(), prev);
        line.insert(CHAIN_KEY.into(), json!(CHAIN_VERSION));
        text.push_str(&Value::Object(line).to_string());
        text.push('\n');
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(io_error)?;
        file.write_all(text.as_bytes()).map_err(io_error)?;
        file.sync_data().map_err(io_error)?;
        Ok(())
    }

    /// État de la chaîne d'empreintes du journal de cette session (voir `verify_chain`).
    /// Lecture seule : rien n'est écrit, même quand la session est en lecture seule.
    pub fn chain_state(&self) -> ChainState {
        verify_chain(&self.journal_path())
    }
}

/// Clé de l'empreinte de la ligne précédente, posée sur chaque ligne écrite.
/// Clé, sous `replay`, de l'ordre de la légende vu par une commande qui lit l'inventaire.
const LEGEND_KEY: &str = "legend";

/// Lignes du journal, l'étape 1 en premier ; une ligne illisible y est `null`, pour que le rang
/// reste celui de l'étape. Journal absent ou illisible : vide.
fn journal_lines(path: &Path) -> Vec<Value> {
    let text = fs::read(path)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    content_lines(&text)
        .map(|l| serde_json::from_str(l).unwrap_or(Value::Null))
        .collect()
}

/// Étape du journal qui a produit chaque couche posée par Cassini, par id de couche : la ligne
/// réussie d'une commande qui écrit une sortie, ou, pour une ouverture dictée d'un repère
/// `out:k.n`, l'étape `k`. Une couche de l'utilisateur (`layer.add`, ouverture d'un fichier à
/// lui) n'y est pas.
fn produced_steps(registry: &Registry, lines: &[Value]) -> HashMap<String, usize> {
    let mut produced = HashMap::new();
    for (i, line) in lines.iter().enumerate() {
        if line.get("error").is_some() || line.get("cancelled").is_some() {
            continue;
        }
        let Some(layer_id) = line.get("layer_id").and_then(Value::as_str) else {
            continue;
        };
        let id = line.get("id").and_then(Value::as_str).unwrap_or_default();
        let Some(spec) = registry.spec(id).filter(|s| !s.output_none) else {
            continue;
        };
        let step = if matches!(id, OPEN_RASTER | OPEN_VECTOR) {
            let path = line.get("params").and_then(|p| p.get("path"));
            match path
                .and_then(Value::as_str)
                .filter(|p| p.starts_with("out:"))
            {
                Some(path) => crate::layer_name::reference_step(path),
                None => None,
            }
        } else if !spec.output_params.is_empty() {
            Some(i + 1)
        } else {
            None
        };
        if let Some(step) = step {
            produced.insert(layer_id.to_string(), step);
        }
    }
    produced
}

/// Nom lisible et style par défaut de la couche que pose l'ordre `id` (paramètres journalisés
/// `logged`) à l'étape `step` ; vides s'il n'en pose pas. Pose une couche : une commande déléguée
/// qui écrit une sortie et dont le résultat porte un `layer_id` (son geste ajoute la couche au
/// projet, comme `analysis.buffer` ; pas `data.convert`, qui n'écrit qu'un fichier), ou une
/// ouverture dictée d'un repère `out:k.n`, nommée et stylée d'après la ligne `k` du journal et
/// son étape. Le style vient de `crate::style::layer::default_style` (bogue 13) : `None` pour une
/// commande sans style par défaut, et toujours pour `layer.open_raster` (un raster garde son style
/// de résultat dicté). `lines` rend les
/// lignes du journal (l'étape 1 en premier) ; `inventory` lit l'inventaire du projet, hors du
/// journal, appelé seulement si une couche de l'utilisateur est citée : une lecture ratée
/// (`Ok(None)`) donne un nom sans nom de couche ; seule une annulation (`Err`) est rendue, pour
/// arrêter la commande. Partagé par l'exécution et le rejeu.
pub(super) fn placed_layer_of(
    registry: &Registry,
    id: &str,
    logged: &Value,
    step: usize,
    lines: impl FnOnce() -> Vec<Value>,
    inventory: impl FnOnce() -> Result<Option<Value>, RegistryError>,
) -> Result<PlacedLayer, RegistryError> {
    Ok(match compose_inputs(registry, id, logged, step, lines) {
        Some((source, params, step, mut names)) => {
            if !crate::layer_name::user_layers(&params, &names).is_empty() {
                if let Some(found) = inventory()? {
                    names.layers = crate::layer_name::inventory_names(&found);
                }
            }
            // Un style par défaut va à une couche vecteur seulement : jamais à un raster ouvert,
            // qui garde le style de résultat dicté et journalisé.
            let style = if id == OPEN_RASTER {
                None
            } else {
                crate::style::layer::default_style(&source, &params)
            };
            PlacedLayer {
                name: Some(crate::layer_name::compose(
                    registry, &source, &params, step, &names,
                )),
                style,
            }
        }
        None => PlacedLayer::default(),
    })
}

/// Lit l'inventaire pour nommer la couche que pose `id`, hors du journal : une annulation est
/// celle de `id` ; toute autre erreur donne `Ok(None)` (un nom plus court).
pub(super) fn naming_inventory(router: &Router, id: &str) -> Result<Option<Value>, RegistryError> {
    match router.call(INVENTORY, json!({})) {
        Ok(inventory) => Ok(Some(inventory)),
        Err(RegistryError::Cancelled(_)) => Err(RegistryError::Cancelled(id.to_string())),
        Err(_) => Ok(None),
    }
}

/// Commande, paramètres, étape et entrées connues du nom de la couche que pose l'ordre `id` ;
/// `None` s'il n'en pose pas (voir `placed_layer_of`).
fn compose_inputs(
    registry: &Registry,
    id: &str,
    logged: &Value,
    step: usize,
    lines: impl FnOnce() -> Vec<Value>,
) -> Option<(String, Value, usize, crate::layer_name::InputNames)> {
    use crate::layer_name::{reference_step, InputNames};
    let spec = registry.spec(id)?;
    let opens = matches!(id, OPEN_RASTER | OPEN_VECTOR);
    let source = logged
        .get("path")
        .and_then(Value::as_str)
        .filter(|p| p.starts_with("out:"))
        .and_then(reference_step);
    let lines = if opens {
        // Une ouverture d'un fichier de l'utilisateur garde le nom de son fichier.
        source?;
        lines()
    } else if spec.runs_in == Some(crate::registry::RunsIn::Qgis)
        && !spec.output_params.is_empty()
        && !spec.output_none
        && spec
            .output_schema
            .get("properties")
            .is_some_and(|p| p.get("layer_id").is_some())
    {
        lines()
    } else {
        return None;
    };
    let (id, params, step) = match source.filter(|_| opens) {
        Some(k) => {
            let line = lines.get(k - 1)?;
            let params = line.get("params").cloned().unwrap_or(Value::Null);
            (line.get("id")?.as_str()?.to_string(), params, k)
        }
        None => (id.to_string(), logged.clone(), step),
    };
    let before = &lines[..lines.len().min(step.saturating_sub(1))];
    let names = InputNames {
        layers: HashMap::new(),
        produced: produced_steps(registry, before),
    };
    Some((id, params, step, names))
}

/// Ids des couches de l'inventaire, dans l'ordre de la légende (de haut en bas).
fn legend_of(inventory: &Value) -> Value {
    let ids = inventory
        .get("layers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|l| l.get("layer_id").and_then(Value::as_str))
        .map(|id| json!(id))
        .collect();
    Value::Array(ids)
}

/// Lit l'inventaire du projet auprès de QGIS, hors du journal. QGIS absent : `style.unavailable`.
fn read_inventory(router: &Router) -> Result<Value, RegistryError> {
    router.call(INVENTORY, json!({})).map_err(|e| match e {
        RegistryError::Unavailable(_) => crate::style::unavailable(),
        other => other,
    })
}

/// Sépare d'un résultat le champ caché des ordres à dicter, pour une commande qui en déclare
/// (`CommandSpec::dictates`). Seuls les ordres qu'elle déclare sont gardés.
fn take_orders(
    spec: &crate::registry::CommandSpec,
    mut value: Value,
) -> Result<(Value, Vec<(String, Value)>), RegistryError> {
    if spec.dictates.is_empty() {
        return Ok((value, Vec::new()));
    }
    let raw = value
        .as_object_mut()
        .and_then(|m| m.remove(ORDERS_FIELD))
        .unwrap_or(Value::Null);
    let mut orders = Vec::new();
    for o in raw.as_array().into_iter().flatten() {
        let command = o.get("command").and_then(Value::as_str).unwrap_or_default();
        // Un ordre que la commande ne déclare pas est un défaut du noyau : jamais ignoré.
        if !spec.dictates.iter().any(|d| d == command) {
            return Err(RegistryError::Failed {
                code: "registry.invalid_order".to_string(),
                message: format!(
                    "La commande « {} » demande l'ordre « {command} », qu'elle ne déclare pas : \
                     rien n'est dicté.",
                    spec.id
                ),
            });
        }
        orders.push((
            command.to_string(),
            o.get("params").cloned().unwrap_or(json!({})),
        ));
    }
    Ok((value, orders))
}

/// Lignes non vides d'un texte de journal : la seule définition d'une ligne écrite.
fn content_lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter(|l| !l.trim().is_empty())
}

fn count_lines(path: &Path) -> Result<usize, JournalError> {
    match fs::read(path) {
        Ok(bytes) => Ok(content_lines(&String::from_utf8_lossy(&bytes)).count()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(e) => Err(io_error(e)),
    }
}

/// Dossier du projet et dossier de travail, sans rien créer.
fn locate(project: &Path) -> Result<(PathBuf, PathBuf), JournalError> {
    let absolute = normalize(&std::path::absolute(project).map_err(io_error)?);
    let project_dir = absolute
        .parent()
        .ok_or_else(|| JournalError::Io("InvalidInput".to_string()))?
        .to_path_buf();
    let stem = absolute
        .file_stem()
        .ok_or_else(|| JournalError::Io("InvalidInput".to_string()))?
        .to_string_lossy()
        .into_owned();
    let work_dir = project_dir.join(format!("{stem}.cassini"));
    Ok((project_dir, work_dir))
}

impl From<&JournalError> for ErrorReport {
    fn from(e: &JournalError) -> Self {
        ErrorReport {
            code: e.code().to_string(),
            message: e.to_string(),
            step: match e {
                JournalError::Diverged { step, .. } | JournalError::UnreadableLine { step } => {
                    Some(*step)
                }
                _ => None,
            },
        }
    }
}

impl From<JournalError> for ErrorReport {
    fn from(e: JournalError) -> Self {
        ErrorReport::from(&e)
    }
}

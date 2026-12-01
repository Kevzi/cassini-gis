//! Registre de commandes : le contrat de AD-6, à la taille minimale.
//!
//! Chaque commande décrit ses paramètres et son résultat par des types Rust ;
//! les schémas JSON (2020-12) en sont engendrés par `schemars`, jamais écrits
//! à la main. Le registre garde une version à types effacés des commandes.

use crate::error::ErrorReport;
use std::collections::BTreeMap;
use std::fmt;

use schemars::{schema_for, JsonSchema};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

/// Commande qui lit l'inventaire du projet auprès de QGIS.
pub const INVENTORY: &str = "project.inventory";

/// Champ caché du résultat d'une commande qui dicte des ordres (`CommandSpec::dictates`) : une
/// liste de `{command, params}`, ôtée du résultat avant toute journalisation ou comparaison.
pub const ORDERS_FIELD: &str = "orders";

/// Code rendu quand l'extension répond à un ordre par un résultat qui ne suit pas le schéma de
/// sortie de la commande (AD-27).
pub const BAD_RESULT: &str = "qgis.bad_result";

/// Version du protocole du noyau.
pub const PROTOCOL_VERSION: u32 = 2;

/// Version de l'API publique du registre (entrée 2.14) : la surface qu'un programme composé
/// emploie (`Registry`, `Command`, `CommandSpec`, `ProgramInfo`, `AddedCommands`,
/// `Registry::with_added`, `recipe`). Distincte de [`PROTOCOL_VERSION`], qui versionne le canal.
/// Elle monte d'un cran à chaque changement incompatible de cette surface.
pub const REGISTRY_API_VERSION: u32 = 1;

/// Nom du programme officiel, annoncé par `system.about` et `session.hello`.
pub const OFFICIAL_PROGRAM: &str = "cassini";

/// Familles (domaines) du catalogue public : réservées au programme officiel. Une commande
/// ajoutée par un programme composé ne peut appartenir à aucune d'elles (amendement d'AD-6,
/// 2026-11-10).
pub const CATALOGUE_FAMILIES: [&str; 14] = [
    "layer", "project", "analysis", "network", "raster", "data", "layout", "geocode", "terrain",
    "coord", "geo", "map", "system", "model",
];

/// Où s'exécute une commande.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunsIn {
    /// Implémentée en Rust dans le noyau.
    Core,
    /// Déléguée à QGIS, déclarée comme telle.
    Qgis,
}

/// Noms des paramètres d'un filtre par attribut neutre (AD-22) : couche, champ, opérateur et
/// valeur. L'opérateur parle le vocabulaire fermé du filtre (`eq`, `ne`, `lt`, `lte`, `gt`,
/// `gte`, `contains`, `begins_with`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeFilter {
    pub layer: String,
    pub field: String,
    pub operator: String,
    pub value: String,
}

/// Description d'une commande, lue par l'IA et les points d'entrée.
#[derive(Debug, Clone, Serialize)]
pub struct CommandSpec {
    pub id: String,
    pub description_fr: String,
    pub description_en: String,
    /// Où la commande s'exécute. `None` = non déclaré, une violation du contrat (2.3).
    pub runs_in: Option<RunsIn>,
    /// Annulable ou non. `None` = non déclaré, une violation du contrat (2.3).
    pub cancellable: Option<bool>,
    /// Noms des fonctions `#[test]` de `core/src/commands/` qui prouvent la commande.
    /// Métadonnée interne : jamais sérialisée dans le catalogue (CLAUDE.md §2.3).
    #[serde(skip)]
    pub tests: Vec<String>,
    /// Paramètres qui désignent un fichier d'entrée, relatif au projet (AD-9) ; un nom
    /// `liste.champ` désigne le champ `champ` de chaque objet du tableau `liste`.
    /// Métadonnée interne : jamais sérialisée dans le catalogue.
    #[serde(skip)]
    pub path_params: Vec<String>,
    /// Paramètres de sortie, dont la valeur est donnée par le noyau dans le
    /// dossier de travail (AD-10). Métadonnée interne : jamais sérialisée.
    #[serde(skip)]
    pub output_params: Vec<String>,
    /// Extension des fichiers de sortie, point compris (défaut `.out`). Une commande dont la
    /// sortie est une couche déclare `.gpkg`. Métadonnée interne : jamais sérialisée.
    #[serde(skip)]
    pub output_ext: String,
    /// Extension tirée d'un paramètre énuméré : (paramètre, [(valeur, extension)]), pour une
    /// commande dont le format de sortie est un paramètre (`data.convert`, AD-10, AD-24). Une
    /// valeur absente ou hors de la table rend `output_ext`. Métadonnée interne : jamais
    /// sérialisée.
    #[serde(skip)]
    pub output_ext_by: Option<(String, Vec<(String, String)>)>,
    /// Paramètre qui reçoit, au rejeu seulement, les ids des couches posées par une exécution
    /// précédente du même journal, à laisser hors du résultat (ticket 5.36). Rempli par le
    /// noyau, jamais par l'appelant. Métadonnée interne : jamais sérialisée.
    #[serde(skip)]
    pub leave_out_param: Option<String>,
    /// Paramètre que le rejeu remplit depuis le résultat journalisé : (paramètre, champ du
    /// résultat). Ôté à l'appel ; le champ est journalisé sous la clé `replay` de la ligne, qui
    /// survit au résumé du résultat, et recopié au rejeu quand il y est (ticket 5.38 : le
    /// centre d'un export à l'échelle). Rempli par le noyau, jamais par l'appelant.
    /// Métadonnée interne : jamais sérialisée.
    #[serde(skip)]
    pub replay_param: Option<(String, String)>,
    /// Paramètre facultatif que la commande remplit elle-même quand l'appelant le tait, et rend
    /// au champ `field` de son résultat : (paramètre, champ). À la différence de
    /// `replay_param`, la valeur de l'appelant est gardée ; la valeur rendue est journalisée
    /// sous la clé `replay` de la ligne et repassée au rejeu, qui ne redécide pas (décision M4 de
    /// l'entrée 10.29 : la date d'un azimut magnétique). Une ligne sans clé `replay` se rejoue
    /// telle quelle. Métadonnée interne : jamais sérialisée.
    #[serde(skip)]
    pub filled_param: Option<(String, String)>,
    /// Vrai pour une commande que seul le noyau appelle, de lui-même, après une autre étape
    /// (ticket 4.9 : `layer.open_raster`). Elle n'est offerte ni au modèle, ni au client MCP, ni
    /// au formulaire du panneau, et `command.run` la refuse. Sérialisé seulement quand il est
    /// vrai : le catalogue des autres commandes reste celui d'avant.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dictated_by_core: bool,
    /// Paramètre de carroyage que le noyau complète quand sa forme est `mgrs` (epic 10,
    /// entrée 31) : `epsg` et `squares`, calculés d'après l'emprise du projet lue auprès de QGIS,
    /// ôtés des paramètres de l'appelant et journalisés pour le rejeu. Métadonnée interne :
    /// jamais sérialisée.
    #[serde(skip)]
    pub mgrs_grid_param: Option<String>,
    /// Paramètre qui reçoit l'inventaire du projet, lu par le noyau auprès de QGIS juste avant
    /// l'exécution, hors du journal (amendement d'AD-30, entrée 11.20). Ôté des paramètres de
    /// l'appelant, jamais journalisé ; même lecture au rejeu. Métadonnée interne : jamais sérialisée.
    #[serde(skip)]
    pub inventory_param: Option<String>,
    /// Commandes `dictated_by_core` que cette commande peut demander au noyau de dicter après sa
    /// ligne, sous le champ caché [`ORDERS_FIELD`] de son résultat, ôté avant journalisation
    /// (amendement d'AD-30). Métadonnée interne : jamais sérialisée.
    #[serde(skip)]
    pub dictates: Vec<String>,
    /// Vrai pour une commande du genre de sortie `none` (amendement d'AD-24) : elle change l'état
    /// du projet sans produire ni couche ni fichier. Le `layer_id` de son résultat désigne une
    /// couche existante : il n'est ni journalisé comme couche posée, ni lié au rejeu.
    /// Métadonnée interne : jamais sérialisée.
    #[serde(skip)]
    pub output_none: bool,
    /// Style que la session dicte (`layer.set_style`) juste après l'ouverture dictée du raster
    /// écrit (`layer.open_raster`), composé d'après le résultat de la commande, si l'extension
    /// annonce `layer.set_style` (bogue du fond noir, 2026-11-09). Sans le geste, le raster est
    /// ouvert sans style, comme avant : ce n'est pas un geste requis. Métadonnée interne :
    /// jamais sérialisée.
    #[serde(skip)]
    pub result_style: Option<crate::style::ResultStyle>,
    /// Filtre par attribut que porte la commande (ticket 5.57) : les noms de ses paramètres
    /// couche, champ, opérateur et valeur, que le garde-fou d'AD-23 (`attribute_guard`) contrôle
    /// contre l'inventaire montré au modèle. Métadonnée interne : jamais sérialisée, le
    /// catalogue et le prompt ne changent pas.
    #[serde(skip)]
    pub attribute_filter: Option<AttributeFilter>,
    /// Système de calcul en mètres que le noyau choisit (changement de cap du 2026-11-12,
    /// entrée 9.16) : (paramètre rempli, paramètre qui désigne la couche d'entrée). Le noyau ôte
    /// la valeur de l'appelant, lit l'inventaire auprès de QGIS hors du journal, y choisit le
    /// code EPSG (`crate::work_crs`) et le journalise avec les paramètres ; le rejeu le relit.
    /// Caché au modèle, au client MCP et au formulaire, comme `out`. Métadonnée interne : jamais
    /// sérialisée.
    #[serde(skip)]
    pub work_crs_param: Option<(String, String)>,
    /// Contrat de réseau (AD-28) : (paramètre `NetworkOptions`, paramètre qui porte le mode
    /// `walk` ou `car`). Le noyau y écrit les valeurs par défaut résolues
    /// (`NetworkOptions::resolve`) avant l'exécution et le journal ; le rejeu les relit telles
    /// quelles. Visible du modèle, contrairement à `work_crs_param`. Métadonnée interne : jamais
    /// sérialisée.
    #[serde(skip)]
    pub network_param: Option<(String, String)>,
    /// Paramètre facultatif dont le noyau écrit la valeur par défaut quand l'appelant le tait :
    /// (paramètre, valeur). Écrite avant l'exécution, donc au journal, que le rejeu relit tel
    /// quel ; l'extension n'en porte aucune (AD-28). Visible du modèle. Métadonnée interne :
    /// jamais sérialisée.
    #[serde(skip)]
    pub default_param: Option<(String, Value)>,
    /// Mise en évidence du résultat d'un plan dans son PDF (changement de cap du 2026-11-12,
    /// entrée 7.9) : paramètre que le noyau remplit, pour un export lancé dans un plan, d'après
    /// les lignes du plan en cours au journal (`crate::focus`). Ôté des paramètres de l'appelant,
    /// journalisé, relu au rejeu sans être recalculé. Caché au modèle, au client MCP et au
    /// formulaire, comme `out`. Métadonnée interne : jamais sérialisée.
    #[serde(skip)]
    pub focus_param: Option<String>,
    /// Schéma JSON des paramètres, engendré depuis le type Rust.
    pub params_schema: Value,
    /// Schéma JSON du résultat, engendré depuis le type Rust.
    pub output_schema: Value,
    /// Exemples de paramètres valides, lus par l'IA.
    pub examples: Vec<Value>,
}

impl CommandSpec {
    /// Construit une description dont les schémas viennent des types `P` et `O`.
    pub fn new<P: JsonSchema, O: JsonSchema>(
        id: &str,
        description_fr: &str,
        description_en: &str,
    ) -> Self {
        CommandSpec {
            id: id.to_string(),
            description_fr: description_fr.to_string(),
            description_en: description_en.to_string(),
            runs_in: None,
            cancellable: None,
            tests: Vec::new(),
            path_params: Vec::new(),
            output_params: Vec::new(),
            output_ext: ".out".to_string(),
            output_ext_by: None,
            leave_out_param: None,
            replay_param: None,
            filled_param: None,
            dictated_by_core: false,
            inventory_param: None,
            mgrs_grid_param: None,
            dictates: Vec::new(),
            output_none: false,
            result_style: None,
            attribute_filter: None,
            work_crs_param: None,
            network_param: None,
            default_param: None,
            focus_param: None,
            params_schema: schema_value::<P>(),
            output_schema: schema_value::<O>(),
            examples: Vec::new(),
        }
    }

    /// Ajoute un exemple de paramètres valides.
    pub fn example(mut self, params: Value) -> Self {
        self.examples.push(params);
        self
    }

    /// Déclare où la commande s'exécute.
    pub fn runs_in(mut self, runs_in: RunsIn) -> Self {
        self.runs_in = Some(runs_in);
        self
    }

    /// Déclare si la commande est annulable.
    pub fn cancellable(mut self, cancellable: bool) -> Self {
        self.cancellable = Some(cancellable);
        self
    }

    /// Déclare les paramètres qui sont des chemins d'entrée relatifs au projet : une chaîne ou
    /// un tableau de chaînes (`dem`, `exclusions`), ou, sous la forme `liste.champ`, le champ
    /// `champ` de chaque objet du tableau `liste` (`criteria.raster`). Un seul niveau : ni
    /// `a.b.c`, ni objet hors d'un tableau.
    pub fn path_params(mut self, names: &[&str]) -> Self {
        self.path_params = names.iter().map(|n| n.to_string()).collect();
        self
    }

    /// Déclare les paramètres de sortie, remplis par le noyau (AD-10).
    pub fn output_params(mut self, names: &[&str]) -> Self {
        self.output_params = names.iter().map(|n| n.to_string()).collect();
        self
    }

    /// Déclare l'extension des fichiers de sortie (point compris, ex. `.gpkg`).
    pub fn output_ext(mut self, ext: &str) -> Self {
        self.output_ext = ext.to_string();
        self
    }

    /// Déclare l'extension des fichiers de sortie tirée de la valeur du paramètre `param` :
    /// `table` associe chaque valeur permise à son extension (point compris, ex. `.shp`).
    /// Limite : un repère `out:<k>.<n>` ne peut pas désigner une telle sortie (il ne porte pas
    /// les paramètres) ; le journal le refuse au lieu de deviner l'extension.
    pub fn output_ext_from(mut self, param: &str, table: &[(&str, &str)]) -> Self {
        self.output_ext_by = Some((
            param.to_string(),
            table
                .iter()
                .map(|(value, ext)| (value.to_string(), ext.to_string()))
                .collect(),
        ));
        self
    }

    /// Extension des fichiers de sortie pour les paramètres `params` d'un appel : celle que la
    /// valeur du paramètre déclaré par `output_ext_from` désigne, sinon `output_ext`.
    pub fn output_ext_for(&self, params: &Value) -> &str {
        self.output_ext_by
            .as_ref()
            .and_then(|(param, table)| {
                let value = params.get(param)?.as_str()?;
                table
                    .iter()
                    .find(|(v, _)| v == value)
                    .map(|(_, ext)| ext.as_str())
            })
            .unwrap_or(&self.output_ext)
    }

    /// Déclare le paramètre que le rejeu remplit des ids de couche à laisser hors du résultat.
    pub fn leave_out_param(mut self, name: &str) -> Self {
        self.leave_out_param = Some(name.to_string());
        self
    }

    /// Déclare le paramètre que le rejeu recopie depuis le champ `field` du résultat journalisé.
    pub fn replay_param(mut self, name: &str, field: &str) -> Self {
        self.replay_param = Some((name.to_string(), field.to_string()));
        self
    }

    /// Déclare le paramètre facultatif que la commande remplit elle-même et rend au champ
    /// `field` de son résultat ; le rejeu le repasse depuis la ligne journalisée (M4, 10.29).
    pub fn filled_param(mut self, name: &str, field: &str) -> Self {
        self.filled_param = Some((name.to_string(), field.to_string()));
        self
    }

    /// Déclare la commande dictée par le noyau seul (ticket 4.9).
    pub fn dictated_by_core(mut self) -> Self {
        self.dictated_by_core = true;
        self
    }

    /// Déclare le paramètre de carroyage que le noyau complète pour la forme `mgrs`.
    pub fn mgrs_grid_param(mut self, name: &str) -> Self {
        self.mgrs_grid_param = Some(name.to_string());
        self
    }

    /// Déclare le paramètre qui reçoit l'inventaire du projet, lu hors du journal (entrée 11.20).
    pub fn inventory_param(mut self, name: &str) -> Self {
        self.inventory_param = Some(name.to_string());
        self
    }

    /// Déclare les commandes dictées que la commande peut demander après sa ligne (entrée 11.20).
    pub fn dictates(mut self, ids: &[&str]) -> Self {
        self.dictates = ids.iter().map(|n| n.to_string()).collect();
        self
    }

    /// Déclare le genre de sortie `none` (amendement d'AD-24).
    pub fn output_none(mut self) -> Self {
        self.output_none = true;
        self
    }

    /// Déclare le style dicté après l'ouverture du raster écrit (bogue du fond noir).
    pub fn result_style(mut self, style: crate::style::ResultStyle) -> Self {
        self.result_style = Some(style);
        self
    }

    /// Déclare le paramètre `name` que le noyau remplit du système de calcul en mètres choisi
    /// pour la couche désignée par le paramètre `layer` (entrée 9.16), ou, quand `layer` est un
    /// `RasterPath`, pour le MNT désigné par ce chemin (ticket 33, voir [`Self::work_crs_on_raster`]).
    pub fn work_crs_param(mut self, name: &str, layer: &str) -> Self {
        self.work_crs_param = Some((name.to_string(), layer.to_string()));
        self
    }

    /// Le système de calcul se choisit-il pour un raster ? Vrai quand `work_crs_param` désigne un
    /// paramètre de type `RasterPath` : le MNT se désigne par chemin, jamais par id de couche, et
    /// le noyau en lit le système dans l'en-tête du fichier (`crate::dem::crs_of`) au lieu de
    /// l'inventaire. Un MNT en degrés est alors reprojeté par un ordre dicté avant la commande
    /// (`raster.reproject_work`).
    pub fn work_crs_on_raster(&self) -> bool {
        self.work_crs_param.as_ref().is_some_and(|(_, target)| {
            self.params_schema
                .get("properties")
                .and_then(|p| p.get(target))
                .is_some_and(|schema| {
                    crate::raster_path::is_raster_path(schema, &self.params_schema)
                })
        })
    }

    /// Déclare le paramètre `name` du contrat de réseau, dont le noyau écrit les valeurs par
    /// défaut d'après le mode lu dans le paramètre `mode` (AD-28).
    pub fn network_param(mut self, name: &str, mode: &str) -> Self {
        self.network_param = Some((name.to_string(), mode.to_string()));
        self
    }

    /// Déclare le paramètre facultatif `name` dont le noyau écrit la valeur `value` quand
    /// l'appelant le tait.
    pub fn default_param(mut self, name: &str, value: Value) -> Self {
        self.default_param = Some((name.to_string(), value));
        self
    }

    /// Déclare le paramètre `name` de mise en évidence du résultat d'un plan, que le noyau
    /// remplit pour un export lancé dans un plan (entrée 7.9).
    pub fn focus_param(mut self, name: &str) -> Self {
        self.focus_param = Some(name.to_string());
        self
    }

    /// Déclare le filtre par attribut de la commande : les noms de ses paramètres couche, champ,
    /// opérateur et valeur (ticket 5.57).
    pub fn attribute_filter(
        mut self,
        layer: &str,
        field: &str,
        operator: &str,
        value: &str,
    ) -> Self {
        self.attribute_filter = Some(AttributeFilter {
            layer: layer.to_string(),
            field: field.to_string(),
            operator: operator.to_string(),
            value: value.to_string(),
        });
        self
    }

    /// Les gestes que l'extension doit annoncer pour que la commande soit offerte (AD-25) :
    /// `project.inventory` si elle lit l'inventaire, puis chaque commande qu'elle dicte. Vide pour
    /// toute autre commande.
    pub fn required_gestures(&self) -> Vec<&str> {
        self.inventory_param
            .as_ref()
            .map(|_| INVENTORY)
            .into_iter()
            .chain(self.dictates.iter().map(String::as_str))
            .collect()
    }

    /// Déclare les noms des tests qui prouvent la commande.
    pub fn tests(mut self, names: &[&str]) -> Self {
        self.tests = names.iter().map(|n| n.to_string()).collect();
        self
    }
}

fn schema_value<T: JsonSchema>() -> Value {
    serde_json::to_value(schema_for!(T)).expect("un schéma engendré se sérialise toujours")
}

/// Une commande Rust du noyau.
pub trait Command {
    type Params: DeserializeOwned + JsonSchema;
    type Output: Serialize + JsonSchema;

    fn spec() -> CommandSpec;
    fn run(&self, params: Self::Params) -> Result<Self::Output, CommandFailure>;
}

/// Échec d'une commande du noyau : un code stable `domaine.cause` (AD-21) et un message français.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandFailure {
    pub code: String,
    pub message: String,
}

impl CommandFailure {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

/// Erreur du registre, avec un code stable `domaine.cause`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    UnknownCommand(String),
    InvalidParams(String),
    /// Le résultat d'une commande n'a pas pu être mis en JSON : un défaut du noyau, pas de l'appelant.
    ResultNotSerializable(String),
    /// La commande est déclarée mais aucun exécutant n'est branché pour elle (QGIS absent).
    Unavailable(String),
    /// La commande a été annulée avant la fin (AD-12) ; porte son id.
    Cancelled(String),
    /// L'extension a répondu à l'ordre par une erreur : son code et son message sont gardés tels quels.
    Delegated {
        code: String,
        message: String,
    },
    /// La commande du noyau s'est exécutée et a échoué, avec son code typé (AD-21).
    Failed {
        code: String,
        message: String,
    },
}

impl RegistryError {
    /// Code stable, destiné aux machines.
    pub fn code(&self) -> &str {
        match self {
            RegistryError::UnknownCommand(_) => "registry.unknown_command",
            RegistryError::InvalidParams(_) => "registry.invalid_params",
            RegistryError::ResultNotSerializable(_) => "registry.result_not_serializable",
            RegistryError::Unavailable(_) => "registry.unavailable",
            RegistryError::Cancelled(_) => "registry.cancelled",
            RegistryError::Delegated { code, .. } | RegistryError::Failed { code, .. } => code,
        }
    }
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegistryError::UnknownCommand(id) => write!(f, "Commande inconnue : « {id} »."),
            RegistryError::InvalidParams(why) => {
                write!(f, "Paramètres invalides (détail technique : {why}).")
            }
            RegistryError::Unavailable(id) => write!(
                f,
                "La commande « {id} » est déléguée à QGIS, qui n'est pas branché : elle ne peut pas s'exécuter."
            ),
            RegistryError::Cancelled(id) => write!(f, "La commande « {id} » a été annulée."),
            RegistryError::Delegated { message, .. } | RegistryError::Failed { message, .. } => {
                write!(f, "{message}")
            }
            RegistryError::ResultNotSerializable(why) => {
                write!(
                    f,
                    "Le résultat n'a pas pu être produit (détail technique : {why})."
                )
            }
        }
    }
}

impl std::error::Error for RegistryError {}

type Handler = Box<dyn Fn(Value) -> Result<Value, RegistryError> + Send + Sync>;

type Validator = Box<dyn Fn(&Value) -> Result<(), RegistryError> + Send + Sync>;

/// Une commande déléguée à QGIS : ses types et sa description, sans implémentation Rust.
pub trait Delegated {
    type Params: DeserializeOwned + JsonSchema;
    type Output: Serialize + JsonSchema;

    fn spec() -> CommandSpec;
}

struct Entry {
    spec: CommandSpec,
    /// Validateur du schéma de sortie, compilé à la première demande (AD-27).
    output_validator: std::sync::OnceLock<Result<jsonschema::Validator, String>>,
    /// Valide les paramètres par le type Rust qui a engendré le schéma.
    validate: Validator,
    /// `None` pour une commande déléguée : il n'y a rien à exécuter en processus.
    handler: Option<Handler>,
}

/// Inscription d'une commande, faite par la commande elle-même dans son fichier :
/// `inventory::submit! { Registration(|r| r.register(MaCommande)) }`.
pub struct Registration(pub fn(&mut Registry));

inventory::collect!(Registration);

/// Identité d'un programme noyau : nom et version, annoncés par `system.about` et
/// `session.hello`. Le programme officiel s'appelle [`OFFICIAL_PROGRAM`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProgramInfo {
    pub name: String,
    pub version: String,
}

impl ProgramInfo {
    /// L'identité du programme officiel : `cassini`, à la version du noyau.
    pub fn official() -> Self {
        ProgramInfo {
            name: OFFICIAL_PROGRAM.to_string(),
            version: crate::VERSION.to_string(),
        }
    }

    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        ProgramInfo {
            name: name.into(),
            version: version.into(),
        }
    }

    /// Vrai pour le programme officiel.
    pub fn is_official(&self) -> bool {
        self.name.trim().eq_ignore_ascii_case(OFFICIAL_PROGRAM)
    }
}

/// Refus d'une composition de programme, au démarrage (entrée 2.14). Chaque message nomme
/// l'identifiant fautif.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgramError {
    /// Le nom du programme est vide ou usurpe celui du programme officiel.
    ProgramName(String),
    /// L'identifiant n'a pas la forme `domaine.verbe`.
    InvalidId(String),
    /// L'identifiant est déjà au registre (officiel, ou ajouté plus tôt).
    DuplicateId(String),
    /// Le domaine de l'identifiant est une famille du catalogue.
    ReservedFamily { id: String, family: String },
    /// La commande ajoutée ne déclare pas `runs_in: core`.
    NotCore(String),
}

impl ProgramError {
    /// Code stable, destiné aux machines.
    pub fn code(&self) -> &'static str {
        match self {
            ProgramError::ProgramName(_) => "program.name",
            ProgramError::InvalidId(_) => "program.invalid_id",
            ProgramError::DuplicateId(_) => "program.duplicate_id",
            ProgramError::ReservedFamily { .. } => "program.reserved_family",
            ProgramError::NotCore(_) => "program.not_core",
        }
    }
}

impl fmt::Display for ProgramError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProgramError::ProgramName(name) => write!(
                f,
                "Le nom de programme « {name} » est refusé : il doit être non vide et différent de « {OFFICIAL_PROGRAM} »."
            ),
            ProgramError::InvalidId(id) => write!(
                f,
                "La commande ajoutée « {id} » est refusée : l'identifiant doit être de la forme `domaine.verbe`, en snake_case."
            ),
            ProgramError::DuplicateId(id) => write!(
                f,
                "La commande ajoutée « {id} » est refusée : cet identifiant est déjà au registre."
            ),
            ProgramError::ReservedFamily { id, family } => write!(
                f,
                "La commande ajoutée « {id} » est refusée : la famille « {family} » appartient au catalogue public."
            ),
            ProgramError::NotCore(id) => write!(
                f,
                "La commande ajoutée « {id} » est refusée : une commande ajoutée doit déclarer `runs_in: core`."
            ),
        }
    }
}

impl std::error::Error for ProgramError {}

type Installer = Box<dyn FnOnce(&mut Registry) + Send + Sync>;

/// Les commandes qu'un programme composé ajoute au registre officiel. Chacune est une
/// [`Command`] Rust : une commande déléguée à QGIS n'est pas ajoutable (AD-24).
#[derive(Default)]
pub struct AddedCommands(Vec<Installer>);

impl AddedCommands {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ajoute une commande à la liste.
    pub fn with<C: Command + Send + Sync + 'static>(mut self, command: C) -> Self {
        self.0
            .push(Box::new(move |registry| registry.register(command)));
        self
    }
}

/// Le registre : id de commande vers description et exécution.
#[derive(Default)]
pub struct Registry {
    entries: BTreeMap<String, Entry>,
    /// Ids inscrits plus d'une fois, une entrée par tentative écartée.
    duplicates: Vec<String>,
    /// Programme qui a composé ce registre ; `None` pour le programme officiel.
    program: Option<ProgramInfo>,
    /// Ids des commandes ajoutées au registre officiel, dans l'ordre des ids.
    added: Vec<String>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Inscrit une commande. Si l'id existe déjà, la première entrée est gardée
    /// et le doublon est noté : `check_contract` le rend (`contract.duplicate_id`).
    pub fn register<C: Command + Send + Sync + 'static>(&mut self, command: C) {
        let spec = C::spec();
        if self.entries.contains_key(&spec.id) {
            self.duplicates.push(spec.id);
            return;
        }
        let validate: Validator = Box::new(|json| {
            serde_json::from_value::<C::Params>(json.clone())
                .map(|_| ())
                .map_err(|e| RegistryError::InvalidParams(e.to_string()))
        });
        let handler: Handler = Box::new(move |json| {
            let params: C::Params = serde_json::from_value(json)
                .map_err(|e| RegistryError::InvalidParams(e.to_string()))?;
            let output = command.run(params).map_err(|f| RegistryError::Failed {
                code: f.code,
                message: f.message,
            })?;
            serde_json::to_value(output)
                .map_err(|e| RegistryError::ResultNotSerializable(e.to_string()))
        });
        self.entries.insert(
            spec.id.clone(),
            Entry {
                spec,
                output_validator: std::sync::OnceLock::new(),
                validate,
                handler: Some(handler),
            },
        );
    }

    /// Inscrit une commande déléguée à QGIS : types et schémas, aucune implémentation.
    /// Même règle de doublon que `register`.
    pub fn register_delegated<D: Delegated>(&mut self) {
        let spec = D::spec();
        if self.entries.contains_key(&spec.id) {
            self.duplicates.push(spec.id);
            return;
        }
        let validate: Validator = Box::new(|json| {
            serde_json::from_value::<D::Params>(json.clone())
                .map(|_| ())
                .map_err(|e| RegistryError::InvalidParams(e.to_string()))
        });
        self.entries.insert(
            spec.id.clone(),
            Entry {
                spec,
                output_validator: std::sync::OnceLock::new(),
                validate,
                handler: None,
            },
        );
    }

    /// Valide des paramètres contre le type de la commande, sans rien exécuter.
    pub fn validate_params(&self, id: &str, params: &Value) -> Result<(), RegistryError> {
        let entry = self
            .entries
            .get(id)
            .ok_or_else(|| RegistryError::UnknownCommand(id.to_string()))?;
        (entry.validate)(params)
    }

    /// Valide un résultat rendu par l'extension contre le schéma de sortie de sa commande, sur le
    /// JSON brut (AD-27). Un écart est `qgis.bad_result` ; le message nomme le chemin fautif dans
    /// le résultat, jamais sa valeur (elle pourrait porter un chemin absolu, AD-9).
    pub fn validate_output(&self, id: &str, result: &Value) -> Result<(), RegistryError> {
        let entry = self
            .entries
            .get(id)
            .ok_or_else(|| RegistryError::UnknownCommand(id.to_string()))?;
        let validator = entry
            .output_validator
            .get_or_init(|| {
                jsonschema::validator_for(&entry.spec.output_schema).map_err(|e| e.to_string())
            })
            .as_ref()
            .map_err(|_| RegistryError::Failed {
                code: BAD_RESULT.to_string(),
                message: format!("Le schéma de sortie de `{id}` est inutilisable."),
            })?;
        // Les ordres cachés d'une commande qui en dicte (`ORDERS_FIELD`) ne font pas partie de son
        // résultat typé : un schéma fermé les refuserait. On valide une copie sans eux.
        let mut typed = result.clone();
        if let Some(map) = typed.as_object_mut() {
            map.remove(ORDERS_FIELD);
        }
        let first = validator
            .iter_errors(&typed)
            .next()
            .map(|error| error.instance_path().to_string());
        match first {
            None => Ok(()),
            Some(at) => {
                let at = if at.is_empty() {
                    "à la racine".to_string()
                } else {
                    format!("à `{at}`")
                };
                Err(RegistryError::Failed {
                    code: BAD_RESULT.to_string(),
                    message: format!(
                        "Le résultat rendu par l'extension pour `{id}` ne suit pas son schéma ({at}) ; rien n'est journalisé."
                    ),
                })
            }
        }
    }

    /// Chaque description, avec un booléen vrai si la commande a une implémentation Rust.
    pub(crate) fn implementations(&self) -> impl Iterator<Item = (&CommandSpec, bool)> {
        self.entries
            .values()
            .map(|e| (&e.spec, e.handler.is_some()))
    }

    /// Les descriptions de toutes les commandes, dans l'ordre des ids.
    pub fn specs(&self) -> impl Iterator<Item = &CommandSpec> {
        self.entries.values().map(|e| &e.spec)
    }

    /// Les ids inscrits plus d'une fois.
    pub(crate) fn duplicate_ids(&self) -> &[String] {
        &self.duplicates
    }

    pub fn spec(&self, id: &str) -> Option<&CommandSpec> {
        self.entries.get(id).map(|e| &e.spec)
    }

    /// Retire une commande du registre ; vrai si elle y était. N'existe que pour le test
    /// d'égalité à l'octet du prompt et de la grammaire du modèle (`cassini-ai`, ticket 4.9) :
    /// aucun code du produit ne doit retirer une commande du registre unique.
    #[doc(hidden)]
    pub fn remove(&mut self, id: &str) -> bool {
        self.entries.remove(id).is_some()
    }

    /// Identité du programme qui a composé ce registre : `cassini` pour le registre officiel.
    pub fn program(&self) -> ProgramInfo {
        self.program.clone().unwrap_or_else(ProgramInfo::official)
    }

    /// Ids des commandes ajoutées au registre officiel : vide pour le programme officiel.
    pub fn added_commands(&self) -> &[String] {
        &self.added
    }

    /// Compose le registre d'un programme : le registre officiel plus les commandes `added`
    /// (entrée 2.14). Le registre refuse, au démarrage, un nom de programme usurpé, un
    /// identifiant mal formé, déjà inscrit ou d'une famille du catalogue, et une commande qui ne
    /// déclare pas `runs_in: core`. Aucune commande n'est chargée à l'exécution : `added` est
    /// compilé dans le programme.
    pub fn with_added(info: ProgramInfo, added: AddedCommands) -> Result<Self, ProgramError> {
        if info.name.trim().is_empty() || info.name.trim().eq_ignore_ascii_case(OFFICIAL_PROGRAM) {
            return Err(ProgramError::ProgramName(info.name));
        }
        let mut registry = Self::standard();
        let mut ids = Vec::new();
        for install in added.0 {
            // Chaque commande s'inscrit seule, le temps d'être inspectée avant d'entrer.
            let mut alone = Self::new();
            install(&mut alone);
            // Exactement une commande par installeur : zéro ou plusieurs est une erreur de
            // composition, jamais ignorée en silence.
            if alone.entries.len() != 1 {
                return Err(ProgramError::InvalidId(format!(
                    "(un ajout doit inscrire exactement une commande, {} inscrites)",
                    alone.entries.len()
                )));
            }
            let (id, entry) = alone.entries.pop_first().expect("une entrée vérifiée");
            if !crate::contract::is_valid_id(&id) {
                return Err(ProgramError::InvalidId(id));
            }
            if registry.entries.contains_key(&id) {
                return Err(ProgramError::DuplicateId(id));
            }
            // Le MCP aplatit l'id en remplaçant le point par un souligné (`mcp::tool_name`) :
            // `layer_add.x` et `layer.add_x` donneraient le même outil, le second serait masqué.
            let flat = id.replace('.', "_");
            if registry.entries.keys().any(|k| k.replace('.', "_") == flat) {
                return Err(ProgramError::DuplicateId(id));
            }
            let family = id.split('.').next().unwrap_or_default();
            if CATALOGUE_FAMILIES.contains(&family) {
                return Err(ProgramError::ReservedFamily {
                    family: family.to_string(),
                    id,
                });
            }
            if entry.spec.runs_in != Some(RunsIn::Core) || entry.handler.is_none() {
                return Err(ProgramError::NotCore(id));
            }
            ids.push(id.clone());
            registry.entries.insert(id, entry);
        }
        ids.sort();
        // `system.about` annonce le programme : l'entrée officielle est remplacée par la même
        // commande, qui connaît l'identité et les commandes ajoutées.
        registry.entries.remove("system.about");
        registry.register(crate::commands::system_about::SystemAbout::announcing(
            &info, &ids,
        ));
        registry.program = Some(info);
        registry.added = ids;
        Ok(registry)
    }

    /// Appelle une commande avec ses paramètres en JSON.
    pub fn call(&self, id: &str, params: Value) -> Result<Value, RegistryError> {
        let entry = self
            .entries
            .get(id)
            .ok_or_else(|| RegistryError::UnknownCommand(id.to_string()))?;
        match &entry.handler {
            Some(handler) => handler(params),
            None => Err(RegistryError::Unavailable(id.to_string())),
        }
    }

    /// Le registre standard du noyau : toutes les commandes qui se sont inscrites
    /// (voir `Registration`). Le registre ne connaît aucune commande par son nom.
    /// L'ordre vient de l'id (BTreeMap), jamais de l'ordre d'inscription.
    pub fn standard() -> Self {
        let mut registry = Self::new();
        for registration in inventory::iter::<Registration> {
            (registration.0)(&mut registry);
        }
        registry
    }
}

/// Ôte d'un schéma les définitions (`$defs`) que rien de visible n'emploie plus, directement ou
/// par une autre définition gardée.
pub fn prune_defs(schema: &mut Value) {
    let Some(map) = schema.as_object_mut() else {
        return;
    };
    let Some(Value::Object(defs)) = map.remove("$defs") else {
        return;
    };
    let mut reached = vec![Value::Object(map.clone()).to_string()];
    let mut kept: Vec<String> = Vec::new();
    loop {
        let before = kept.len();
        for (key, def) in &defs {
            let target = format!("\"#/$defs/{key}\"");
            if !kept.contains(key) && reached.iter().any(|t| t.contains(&target)) {
                kept.push(key.clone());
                reached.push(def.to_string());
            }
        }
        if kept.len() == before {
            break;
        }
    }
    let defs: serde_json::Map<String, Value> =
        defs.into_iter().filter(|(k, _)| kept.contains(k)).collect();
    if !defs.is_empty() {
        map.insert("$defs".into(), Value::Object(defs));
    }
}

impl From<&RegistryError> for ErrorReport {
    fn from(e: &RegistryError) -> Self {
        ErrorReport {
            code: e.code().to_string(),
            message: e.to_string(),
            step: None,
        }
    }
}

impl From<RegistryError> for ErrorReport {
    fn from(e: RegistryError) -> Self {
        ErrorReport::from(&e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";

    #[test]
    fn schemas_are_generated_in_2020_12() {
        let registry = Registry::standard();
        let spec = registry.spec("system.about").unwrap();
        assert_eq!(spec.params_schema["$schema"], DIALECT);
        assert_eq!(spec.output_schema["$schema"], DIALECT);
        assert!(spec.output_schema["properties"]["core_version"].is_object());
        assert_eq!(spec.params_schema["additionalProperties"], false);
        assert_eq!(spec.runs_in, Some(RunsIn::Core));
    }

    #[test]
    fn system_about_returns_the_versions() {
        let out = Registry::standard()
            .call("system.about", json!({}))
            .unwrap();
        assert_eq!(
            out,
            json!({"core_version": crate::VERSION, "protocol_version": 2,
                "program_name": "cassini", "program_version": crate::VERSION,
                "added_commands": []})
        );
    }

    #[test]
    fn unknown_id_gives_unknown_command() {
        let err = Registry::standard().call("foo.bar", json!({})).unwrap_err();
        assert_eq!(err.code(), "registry.unknown_command");
        assert!(err.to_string().contains("foo.bar"));
    }

    #[test]
    fn unknown_field_gives_invalid_params() {
        let err = Registry::standard()
            .call("system.about", json!({"x": 1}))
            .unwrap_err();
        assert_eq!(err.code(), "registry.invalid_params");
    }

    #[test]
    fn every_declared_example_validates_its_params() {
        let registry = Registry::standard();
        let mut seen = 0;
        for spec in registry.specs() {
            for example in &spec.examples {
                registry.validate_params(&spec.id, example).unwrap();
                seen += 1;
            }
        }
        assert!(seen >= 1);
    }

    #[test]
    fn validate_output_accepts_the_already_built_delegated_commands() {
        let registry = Registry::standard();
        registry
            .validate_output(
                "data.reproject",
                &json!({"layer_id": "r_1", "name": "Reprojetée", "feature_count": 12, "crs": "EPSG:2154"}),
            )
            .unwrap();
        registry
            .validate_output("layer.remove", &json!({"layer_id": "routes_1a2b3c"}))
            .unwrap();
        // Et refuse un résultat mal formé de ces mêmes commandes.
        for (id, bad) in [
            ("data.reproject", json!({"layer_id": "r_1"})),
            ("layer.remove", json!({"layer_id": 5})),
        ] {
            let err = registry.validate_output(id, &bad).unwrap_err();
            assert_eq!(err.code(), BAD_RESULT);
        }
    }

    #[test]
    fn every_registered_output_schema_compiles() {
        let registry = Registry::standard();
        for spec in registry.specs() {
            jsonschema::validator_for(&spec.output_schema)
                .unwrap_or_else(|e| panic!("{} : {e}", spec.id));
        }
    }

    #[test]
    fn validate_output_on_an_unknown_id_is_an_unknown_command() {
        let err = Registry::standard()
            .validate_output("foo.bar", &json!({}))
            .unwrap_err();
        assert_eq!(err.code(), "registry.unknown_command");
    }

    #[derive(serde::Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    struct NoParams {}

    #[derive(Serialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    struct ClosedOutput {
        ok: bool,
    }

    struct Closed;
    impl Delegated for Closed {
        type Params = NoParams;
        type Output = ClosedOutput;
        fn spec() -> CommandSpec {
            CommandSpec::new::<NoParams, ClosedOutput>("test.closed", "Fermée.", "Closed.")
                .runs_in(RunsIn::Qgis)
                .cancellable(false)
                .tests(&["validate_output_ignores_the_hidden_orders"])
        }
    }

    #[test]
    fn validate_output_ignores_the_hidden_orders() {
        let mut registry = Registry::new();
        registry.register_delegated::<Closed>();
        let orders = json!([{"command": "layer.open_raster", "params": {}}]);
        registry
            .validate_output("test.closed", &json!({"ok": true, ORDERS_FIELD: orders}))
            .unwrap();
        // Un autre champ en trop reste refusé : le schéma est bien fermé.
        let err = registry
            .validate_output("test.closed", &json!({"ok": true, "extra": 1}))
            .unwrap_err();
        assert_eq!(err.code(), BAD_RESULT);
    }

    #[test]
    fn standard_registry_is_sorted_by_id() {
        let ids: Vec<String> = Registry::standard().entries.keys().cloned().collect();
        let mut sorted = ids.clone();
        sorted.sort();
        assert_eq!(ids, sorted);
        assert!(ids.contains(&"system.about".to_string()));
    }
    macro_rules! added_command {
        ($name:ident, $id:literal, $runs_in:expr) => {
            struct $name;
            impl Command for $name {
                type Params = NoParams;
                type Output = ClosedOutput;
                fn spec() -> CommandSpec {
                    let spec = CommandSpec::new::<NoParams, ClosedOutput>($id, "Essai.", "Test.")
                        .cancellable(false);
                    match $runs_in {
                        Some(runs_in) => spec.runs_in(runs_in),
                        None => spec,
                    }
                }
                fn run(&self, _params: NoParams) -> Result<ClosedOutput, CommandFailure> {
                    Ok(ClosedOutput { ok: true })
                }
            }
        };
    }

    added_command!(Fine, "exemple.fine", Some(RunsIn::Core));
    added_command!(Second, "autre.second", Some(RunsIn::Core));
    added_command!(InFamily, "layer.foo", Some(RunsIn::Core));
    added_command!(Official, "terrain.slope", Some(RunsIn::Core));
    added_command!(Undeclared, "exemple.none", None);
    added_command!(ToQgis, "exemple.qgis", Some(RunsIn::Qgis));
    added_command!(Malformed, "exemple", Some(RunsIn::Core));
    added_command!(Shadowed, "exemple_fine.x", Some(RunsIn::Core));
    added_command!(FineX, "exemple.fine_x", Some(RunsIn::Core));

    #[test]
    fn an_installer_must_register_exactly_one_command() {
        let mut none = AddedCommands::new();
        none.0.push(Box::new(|_| {}));
        let err = compose(none).err().unwrap();
        assert_eq!(err.code(), "program.invalid_id");
        let mut two = AddedCommands::new();
        two.0.push(Box::new(|r| {
            r.register(Fine);
            r.register(Second);
        }));
        let err = compose(two).err().unwrap();
        assert_eq!(err.code(), "program.invalid_id");
    }

    #[test]
    fn an_id_flattening_to_the_same_mcp_name_is_a_duplicate() {
        // Le nom MCP aplati d'un id déjà au registre ne peut pas être repris par un autre id.
        // Entre deux ajouts : `exemple.fine_x` puis `exemple_fine.x`.
        let err = compose(AddedCommands::new().with(FineX).with(Shadowed))
            .err()
            .unwrap();
        assert_eq!(err, ProgramError::DuplicateId("exemple_fine.x".into()));
    }

    fn compose(added: AddedCommands) -> Result<Registry, ProgramError> {
        Registry::with_added(ProgramInfo::new("derive", "1.2.3"), added)
    }

    #[test]
    fn an_added_command_is_served_and_announced() {
        let registry = compose(AddedCommands::new().with(Second).with(Fine)).unwrap();
        assert_eq!(
            registry.call("exemple.fine", json!({})).unwrap(),
            json!({"ok": true})
        );
        assert_eq!(registry.added_commands(), ["autre.second", "exemple.fine"]);
        assert_eq!(registry.program(), ProgramInfo::new("derive", "1.2.3"));
        assert_eq!(
            registry.call("system.about", json!({})).unwrap(),
            json!({"core_version": crate::VERSION, "protocol_version": PROTOCOL_VERSION,
                "program_name": "derive", "program_version": "1.2.3",
                "added_commands": ["autre.second", "exemple.fine"]})
        );
        // Le registre officiel est intact : rien n'a fui dans `standard()`.
        let official = Registry::standard();
        assert!(official.spec("exemple.fine").is_none());
        assert!(official.added_commands().is_empty());
        assert_eq!(official.program(), ProgramInfo::official());
    }

    #[test]
    fn a_catalogue_family_is_refused_naming_the_id_and_the_family() {
        let err = compose(AddedCommands::new().with(InFamily)).err().unwrap();
        assert_eq!(
            err,
            ProgramError::ReservedFamily {
                id: "layer.foo".into(),
                family: "layer".into()
            }
        );
        assert!(err.to_string().contains("layer.foo") && err.to_string().contains("layer"));
        // Toute famille du catalogue est réservée, et le registre n'en emploie pas d'autre.
        let standard = Registry::standard();
        for family in CATALOGUE_FAMILIES {
            assert!(standard
                .specs()
                .any(|s| s.id.starts_with(&format!("{family}."))));
        }
        for spec in standard.specs() {
            let domain = spec.id.split('.').next().unwrap();
            assert!(
                domain == "test" || CATALOGUE_FAMILIES.contains(&domain),
                "{}",
                spec.id
            );
        }
    }

    #[test]
    fn an_official_id_is_a_duplicate_and_an_added_id_cannot_be_added_twice() {
        let err = compose(AddedCommands::new().with(Official)).err().unwrap();
        assert_eq!(err, ProgramError::DuplicateId("terrain.slope".into()));
        let err = compose(AddedCommands::new().with(Fine).with(Fine))
            .err()
            .unwrap();
        assert_eq!(err, ProgramError::DuplicateId("exemple.fine".into()));
    }

    #[test]
    fn runs_in_must_be_core_and_the_id_well_formed() {
        for (added, id) in [
            (AddedCommands::new().with(Undeclared), "exemple.none"),
            (AddedCommands::new().with(ToQgis), "exemple.qgis"),
        ] {
            let err = compose(added).err().unwrap();
            assert_eq!(err, ProgramError::NotCore(id.into()));
            assert!(err.to_string().contains(id));
        }
        let err = compose(AddedCommands::new().with(Malformed)).err().unwrap();
        assert_eq!(err, ProgramError::InvalidId("exemple".into()));
    }

    #[test]
    fn a_program_cannot_take_the_official_name() {
        for name in [
            "cassini",
            "Cassini",
            " ",
            " cassini",
            "cassini ",
            " CASSINI ",
        ] {
            let err = Registry::with_added(ProgramInfo::new(name, "1"), AddedCommands::new())
                .err()
                .unwrap();
            assert_eq!(err.code(), "program.name");
        }
    }
}

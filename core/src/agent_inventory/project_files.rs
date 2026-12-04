//! Fichiers de données posés à côté du projet (bug 11) : `unloaded_files` de la vue du modèle.
//!
//! L'entraînement n'accepte un `layer.add` que sur un chemin de `unloaded_files`. Le noyau liste
//! donc, en lecture seule et de façon bornée, les fichiers de données du dossier du projet, et en
//! montre au plus `MAX_UNLOADED_FILES` au modèle, ceux que la demande désigne d'abord. Les chemins
//! sont relatifs au dossier du fichier de projet, en séparateurs `/` (AD-9) ; aucun chemin absolu
//! n'est montré. La liste ne va qu'au modèle local, dans le processus : `project.inventory` brut
//! (IA externe, AD-29) et journal n'en portent rien, et le rejeu ne compose pas.
//!
//! Bornes du parcours : le dossier du projet et ses sous-dossiers jusqu'à `MAX_DEPTH` niveaux,
//! au plus `MAX_ENTRIES_READ` entrées lues, comptées dans l'ordre où le système les rend (seules
//! les entrées gardées sont ensuite rangées par nom, puis la liste par chemin) ; ni entrée
//! cachée (`.`), ni dossier `*.cassini` (dossier de travail du noyau), ni lien symbolique ;
//! seules les extensions lues par `layer.add` ou `data.convert_raster` ; un chemin de plus de
//! `MAX_PATH_CHARS` caractères est écarté. Un dossier illisible ou absent ne donne rien, jamais
//! une erreur.

use std::cmp::Reverse;
use std::collections::{BTreeSet, HashSet};
use std::fs::FileType;
use std::path::Path;

use serde_json::{json, Value};

use super::sorted_view::words;

/// Nombre maximal de fichiers montrés au modèle (l'entraînement en montre 0 à 2).
pub const MAX_UNLOADED_FILES: usize = 5;

/// Profondeur maximale du parcours : sous-dossiers du dossier du projet, jusqu'à 3 niveaux.
pub const MAX_DEPTH: usize = 3;

/// Nombre maximal d'entrées de dossier lues par un parcours.
pub const MAX_ENTRIES_READ: usize = 5_000;

/// Longueur maximale, en caractères, d'un chemin relatif listé.
pub const MAX_PATH_CHARS: usize = 200;

/// Extensions des fichiers vecteur lus par `layer.add`.
const VECTOR_EXTENSIONS: [&str; 5] = ["gpkg", "shp", "geojson", "parquet", "csv"];

/// Extensions des fichiers raster lus par `layer.add` ou `data.convert_raster`.
const RASTER_EXTENSIONS: [&str; 6] = ["tif", "tiff", "asc", "img", "jp2", "vrt"];

/// Un fichier de données à côté du projet : chemin relatif au dossier du projet (séparateurs
/// `/`) et sorte, `vector` ou `raster` (la forme d'une entrée de `unloaded_files`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataFile {
    pub path: String,
    pub kind: &'static str,
}

/// Les fichiers de données du dossier `project_dir` (bornes de la doc du module), triés par
/// chemin. Dossier illisible ou absent : liste vide.
pub fn data_files(project_dir: &Path) -> Vec<DataFile> {
    let mut out = Vec::new();
    let mut budget = MAX_ENTRIES_READ;
    walk(project_dir, "", 0, &mut budget, &mut out);
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

/// Les fichiers que l'inventaire `learned` (forme apprise) déclare dans `unloaded_files` : son
/// `path` et sa sorte, `vector` ou `raster`. Une entrée sans `path` texte, ou d'une autre sorte,
/// est ignorée ; clé absente ou qui n'est pas une liste : aucun fichier. Source des fichiers quand
/// aucun dossier de projet n'est lu (`cassini plan` sans `--project`, banc des mesures).
pub fn declared_data_files(learned: &Value) -> Vec<DataFile> {
    learned
        .get("unloaded_files")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let path = entry.get("path").and_then(Value::as_str)?;
            let kind = match entry.get("kind").and_then(Value::as_str)? {
                "vector" => "vector",
                "raster" => "raster",
                _ => return None,
            };
            Some(DataFile {
                path: path.to_string(),
                kind,
            })
        })
        .collect()
}

/// Parcourt `dir` (chemin relatif `prefix`, à la profondeur `depth`) en décomptant `budget`.
fn walk(dir: &Path, prefix: &str, depth: usize, budget: &mut usize, out: &mut Vec<DataFile>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut read: Vec<(String, FileType)> = Vec::new();
    for entry in entries {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let Ok(entry) = entry else { continue };
        // Un nom qui n'est pas de l'Unicode valide ne peut pas être montré : ignoré.
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        // `file_type` ne suit pas les liens : un lien symbolique se reconnaît ici.
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        read.push((name, file_type));
    }
    read.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, file_type) in read {
        if name.starts_with('.') || file_type.is_symlink() {
            continue;
        }
        let path = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        if file_type.is_dir() {
            if depth < MAX_DEPTH && !name.to_lowercase().ends_with(".cassini") {
                walk(&dir.join(&name), &path, depth + 1, budget, out);
            }
        } else if file_type.is_file() && path.chars().count() <= MAX_PATH_CHARS {
            if let Some(kind) = kind_of(&name) {
                out.push(DataFile { path, kind });
            }
        }
    }
}

/// Sorte d'un fichier de données par son extension (casse ignorée) ; `None` pour un autre.
fn kind_of(name: &str) -> Option<&'static str> {
    let (_, extension) = name.rsplit_once('.')?;
    let extension = extension.to_lowercase();
    if VECTOR_EXTENSIONS.contains(&extension.as_str()) {
        Some("vector")
    } else if RASTER_EXTENSIONS.contains(&extension.as_str()) {
        Some("raster")
    } else {
        None
    }
}

/// L'inventaire `learned` (forme apprise) dont `unloaded_files` montre au plus
/// `MAX_UNLOADED_FILES` des `files` : sans ceux déjà ouverts (même chemin qu'une `source` raster,
/// ou même nom de fichier qu'une `source` vecteur ou qu'une `source` raster sans `/`, casse
/// ignorée), ceux dont le chemin partage le
/// plus de mots avec `request` en tête, puis dans l'ordre des chemins. Rien d'autre ne change.
pub fn with_unloaded_files(mut learned: Value, files: &[DataFile], request: &str) -> Value {
    let mut raster_sources: HashSet<String> = HashSet::new();
    // Noms de fichier qui cachent tout fichier du même nom : sources vecteur, et sources raster
    // réduites à un nom (repli de l'extension quand le raster est hors du projet).
    let mut names: HashSet<String> = HashSet::new();
    for layer in learned
        .get("layers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(source) = layer.get("source").and_then(Value::as_str) else {
            continue;
        };
        let source = source.replace('\\', "/").to_lowercase();
        if layer.get("kind").and_then(Value::as_str) == Some("raster") {
            if !source.contains('/') {
                names.insert(source.clone());
            }
            raster_sources.insert(source);
        } else {
            // Une source vecteur peut porter `|layername=…` après le fichier.
            let file = source.split('|').next().unwrap_or_default();
            names.insert(file_name(file).to_string());
        }
    }
    let wanted = request_words(request);
    let mut kept: Vec<(Reverse<usize>, &DataFile)> = files
        .iter()
        .filter(|f| {
            let path = f.path.to_lowercase();
            !raster_sources.contains(&path) && !names.contains(file_name(&path))
        })
        .map(|f| (Reverse(shared_words(&f.path, &wanted)), f))
        .collect();
    // À score égal, l'ordre des chemins.
    kept.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.path.cmp(&b.1.path)));
    let shown: Vec<Value> = kept
        .into_iter()
        .take(MAX_UNLOADED_FILES)
        .map(|(_, f)| json!({"path": f.path, "kind": f.kind}))
        .collect();
    if let Some(map) = learned.as_object_mut() {
        map.insert("unloaded_files".into(), Value::Array(shown));
    }
    learned
}

/// Dernier segment d'un chemin en séparateurs `/`.
fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Les mots normalisés de la demande d'au moins 3 signes, dont une lettre.
fn request_words(request: &str) -> BTreeSet<String> {
    words(request)
        .into_iter()
        .filter(|w| w.chars().count() >= 3 && w.chars().any(char::is_alphabetic))
        .collect()
}

/// Nombre de mots distincts de `wanted` présents dans le chemin sans son extension.
fn shared_words(path: &str, wanted: &BTreeSet<String>) -> usize {
    let stem = match path.rsplit_once('.') {
        Some((stem, ext)) if !ext.contains('/') => stem,
        _ => path,
    };
    let mine: BTreeSet<String> = words(stem).into_iter().collect();
    mine.intersection(wanted).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "cassini-project-files-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(dir: &Path, relative: &str) {
        let path = dir.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
    }

    fn paths(files: &[DataFile]) -> Vec<&str> {
        files.iter().map(|f| f.path.as_str()).collect()
    }

    fn file(path: &str, kind: &'static str) -> DataFile {
        DataFile {
            path: path.to_string(),
            kind,
        }
    }

    #[test]
    fn data_files_are_listed_relative_sorted_and_bounded() {
        let dir = temp_dir("bornes");
        touch(&dir, "p.qgz");
        touch(&dir, "communes.gpkg");
        touch(&dir, "donnees/limites_cantons.gpkg");
        touch(&dir, "donnees/MNT.TIF");
        touch(&dir, "donnees/lisez-moi.txt");
        touch(&dir, "a/b/c/profond.shp");
        touch(&dir, "a/b/c/d/trop_profond.shp");
        touch(&dir, "p.cassini/1-analysis.buffer.gpkg");
        touch(&dir, "AUTRE.CASSINI/2-x.gpkg");
        touch(&dir, ".cache/cache.gpkg");
        touch(&dir, ".cache.gpkg");
        touch(&dir, &format!("{}.gpkg", "n".repeat(201)));
        let files = data_files(&dir);
        assert_eq!(
            paths(&files),
            [
                "a/b/c/profond.shp",
                "communes.gpkg",
                "donnees/MNT.TIF",
                "donnees/limites_cantons.gpkg",
            ]
        );
        assert_eq!(files[2].kind, "raster");
        assert_eq!(files[3].kind, "vector");
        assert!(files.iter().all(|f| !f.path.contains('\\')));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_folder_gives_no_file() {
        let parent = temp_dir("absent");
        assert!(data_files(&parent.join("nulle-part")).is_empty());
        let _ = std::fs::remove_dir_all(&parent);
    }

    #[test]
    fn every_known_extension_is_listed_with_its_kind() {
        let dir = temp_dir("extensions");
        for ext in VECTOR_EXTENSIONS.iter().chain(&RASTER_EXTENSIONS) {
            touch(&dir, &format!("f.{}", ext.to_uppercase()));
        }
        touch(&dir, "f.dbf");
        touch(&dir, "f.qgz");
        let files = data_files(&dir);
        assert_eq!(
            files.len(),
            VECTOR_EXTENSIONS.len() + RASTER_EXTENSIONS.len()
        );
        for f in &files {
            let ext = f.path.rsplit_once('.').unwrap().1.to_lowercase();
            let expected = if VECTOR_EXTENSIONS.contains(&ext.as_str()) {
                "vector"
            } else {
                "raster"
            };
            assert_eq!(f.kind, expected, "{}", f.path);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_entries_read_are_bounded() {
        let dir = temp_dir("plafond");
        for i in 0..(MAX_ENTRIES_READ + 50) {
            std::fs::write(dir.join(format!("f{i:05}.gpkg")), b"").unwrap();
        }
        assert_eq!(data_files(&dir).len(), MAX_ENTRIES_READ);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_is_not_followed() {
        let dir = temp_dir("lien");
        let outside = temp_dir("lien-dehors");
        touch(&outside, "secret.gpkg");
        std::os::unix::fs::symlink(&outside, dir.join("lien")).unwrap();
        std::os::unix::fs::symlink(outside.join("secret.gpkg"), dir.join("s.gpkg")).unwrap();
        assert!(data_files(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn declared_files_are_read_from_the_inventory() {
        let learned = json!({"unloaded_files": [
            {"path": "limites/cantons.geojson", "kind": "vector"},
            {"path": "dem/nord.tif", "kind": "raster"},
            {"path": "notes.pdf", "kind": "document"},
            {"kind": "vector"},
            {"path": "sans_sorte.gpkg"},
        ]});
        assert_eq!(
            declared_data_files(&learned),
            [
                file("limites/cantons.geojson", "vector"),
                file("dem/nord.tif", "raster")
            ]
        );
        // Clé absente ou qui n'est pas une liste : aucun fichier.
        assert!(declared_data_files(&json!({"layers": []})).is_empty());
        assert!(declared_data_files(&json!({"unloaded_files": "x"})).is_empty());
    }

    #[test]
    fn opened_files_are_left_out_and_the_request_ranks_first() {
        let learned = json!({"project": {}, "unloaded_files": [], "layers": [
            {"layer_id": "communes_1", "kind": "vector", "source": "Communes.gpkg|layername=communes"},
            {"layer_id": "mnt_1", "kind": "raster", "source": "dem/mnt.tif"},
            // Raster hors du projet : l'extension n'en rend que le nom.
            {"layer_id": "ortho_1", "kind": "raster", "source": "Ortho.TIF"},
        ]});
        let mut files = vec![
            file("communes.gpkg", "vector"),
            file("dem/mnt.tif", "raster"),
            file("autre/mnt.tif", "raster"),
            file("dem/ortho.tif", "raster"),
            file("ortho.tif", "raster"),
        ];
        for i in 0..40 {
            files.push(file(&format!("couches/c{i:02}.gpkg"), "vector"));
        }
        files.push(file("donnees/limites_cantons.gpkg", "vector"));
        files.push(file("donnees/cantons.gpkg", "vector"));
        let view = with_unloaded_files(learned.clone(), &files, "Ajoute les limites des cantons");
        let shown: Vec<&str> = view["unloaded_files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["path"].as_str().unwrap())
            .collect();
        assert_eq!(
            shown,
            [
                "donnees/limites_cantons.gpkg",
                "donnees/cantons.gpkg",
                // Même nom qu'un raster ouvert, autre chemin : listé.
                "autre/mnt.tif",
                "couches/c00.gpkg",
                "couches/c01.gpkg",
            ]
        );
        assert_eq!(
            view["unloaded_files"][0],
            json!({"path": "donnees/limites_cantons.gpkg", "kind": "vector"})
        );
        assert_eq!(view["unloaded_files"][2]["kind"], "raster");
        // Le reste de l'inventaire ne change pas.
        assert_eq!(view["layers"], learned["layers"]);
        // Aucun fichier : une liste vide.
        let none = with_unloaded_files(learned, &[], "x");
        assert_eq!(none["unloaded_files"], json!([]));
    }
}

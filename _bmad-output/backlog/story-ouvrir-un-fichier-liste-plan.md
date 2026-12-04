---
title: "Famille d'entraînement ouvrir_fichier_liste"
type: 'feature'
ticket: '25'
created: '2026-12-04'
status: 'built'
baseline_revision: '6effb01547b89d8b23674e1e472bbeaf97e462f6'
route: 'full'
route_source: 'auto'
risk: 'medium'
review: 'quick'
review_source: 'auto'
lenses_ran: ['quick']
review_loop_iteration: 0
context: []
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** La famille `ouverture` n'enseigne que des vecteurs désignés par leur chemin ou leur thème ; rien n'apprend au modèle à choisir parmi `unloaded_files` le fichier qu'un mot de la demande désigne, ni à ouvrir un GeoTIFF listé.

**Approach:** Nouvelle famille `ouvrir_fichier_liste` dans `training/src/families/project_data.rs` : un inventaire liste 2 à 5 fichiers (vecteurs et GeoTIFF, en sous-dossiers, noms tirés de thèmes du générateur) ; la demande désigne un fichier par un mot de son nom (« ouvre le MNT nord », « ajoute les cantons »), ou deux fichiers, ou un mot ambigu ou absent. Attendus : `layer.add` `path`/`raster` sur le chemin exact, deux `layer.add` dans l'ordre de la demande, ou une question (`common::question`). Inscrite dans `families/mod.rs` avec un poids modeste.

## Boundaries & Constraints

**Always:** exemples qui passent `validate` ; jeu reproductible à l'octet ; tournures en français naturel, variées (Ouvre, Ajoute, Charge, Affiche, Mets sur la carte).

**Never:** modifier la famille `ouverture`, le noyau, l'extension, le prompt ; inventer un chemin absent de `unloaded_files` dans un attendu.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Vecteur par un mot | `limites/cantons.geojson` + 2 autres ; « Ajoute les cantons » | `layer.add {path: "limites/cantons.geojson"}` | aucune |
| GeoTIFF par un mot | `donnees/mnt_nord.tif` + autres ; « Ouvre le MNT nord » | `layer.add {raster: "donnees/mnt_nord.tif"}` | aucune |
| Deux fichiers | « Ouvre les cantons et le MNT nord » | deux `layer.add`, cet ordre | aucune |
| Ambigu | `mnt_nord.tif` et `mnt_sud.tif` ; « Ouvre le MNT » | question qui nomme les deux | aucune |
| Absent | aucun fichier de gares ; « Ouvre les gares » | question : aucun fichier listé ne correspond | aucune |

</frozen-after-approval>

## Code Map

- `training/src/families/project_data.rs` -- `ouverture` (l. ~425) et `other_file` comme modèles ; `Builder::add_file(rng, key, ext)` pose un fichier non ouvert.
- `training/src/inventories.rs` -- `File`, `add_file`, `finish` (écrit `unloaded_files` avec `kind`), thèmes (`Theme`, `Geom::Raster`).
- `training/src/families/mod.rs` -- table des familles (`Family { name, ... }`) : poids et nom ; vérifier les tests qui comptent les familles.
- `training/src/families/common.rs` -- `question(text)`, `calls(...)`, `finish`.
- `training/src/lib.rs` -- `validate` (accepte `layer.add` `raster` d'un fichier listé depuis le bug 19).
- `training/src/families/tests/` -- ajouter les tests de la famille.
- `docs/entrainement-du-modele.md` -- ligne de la famille dans le tableau.

## Tasks & Acceptance

**Execution:**
- [x] famille et inscription -- critères 1 à 3.
- [x] tests -- critère 5.
- [x] régénération deux fois (graine 1, `--count 8600`), comparaison, résumé par famille -- critère 4, résultat dans Implementation Notes.
- [x] doc -- ligne du tableau.

**Acceptance Criteria:**
- Given `cargo test -p cassini-training --locked`, clippy et fmt, when ils tournent, then ils sont verts.

## Implementation Notes

- Famille `ouvrir_fichier_liste` (`training/src/families/project_data.rs`), poids 3, inscrite après `ouverture` dans `families/mod.rs`. `ouverture` n'est pas modifiée ; ni le noyau, ni l'extension, ni le prompt.
- Tirage sur 21 : un vecteur (6, dont 1/4 devant son jumeau d'un autre millésime, désigné « les gares 2024 »), un GeoTIFF (5 : `mnt.tif` seul ou une dalle `mnt_<qualificatif>.tif`, parfois devant une autre dalle), deux fichiers (4 : vecteur et dalle, deux vecteurs, deux dalles ; l'ordre des appels suit la demande), ambigu (3 : deux dalles et « le MNT », ou deux millésimes et « les gares »), absent (3 : un thème vecteur ou « le MNT », exclu aussi des couches du projet). Des fichiers non nommés complètent à 2 à 5 fichiers listés, en sous-dossiers (`limites/`, `sig/`, `rasters/`, `donnees/mnt/`…).
- Noms tirés des thèmes : seuls les thèmes vecteur dont un nom de fichier porte le pluriel replié (`gares_rer` pour « gares ») sont désignables. Une garde (`matching`, mots du nom séparés par `_`) vérifie qu'un fichier désigné l'est seul, qu'une question ambiguë en nomme au moins deux, qu'une question d'absence n'en nomme aucun ; sinon le tirage est rejeté. Le plan n'utilise que des chemins écrits dans `unloaded_files`.
- Questions : « Plusieurs fichiers listés correspondent au MNT : a et b. Lequel faut-il ouvrir ? » ; « Aucun fichier listé ne correspond aux gares (fichiers non ouverts : …). Quel fichier faut-il ouvrir ? ».
- Verbes : Ouvre, Ouvre-moi, Ajoute (au projet, à la carte), Charge (dans le projet), Affiche, Mets … sur la carte, Peux-tu ouvrir, Tu peux charger ; « le fichier des … » une fois sur cinq. Pas de CSV (il demanderait `crs`).
- Petit ajout dans `inventories.rs` : `Builder::add_file_at(key, path)`, qui pose un fichier à un chemin choisi par la famille et accepte plusieurs fichiers d'un même thème (deux dalles de MNT). `add_file` est inchangé.
- Tests : `training/src/families/tests/listed_files.rs` (3 tests : chemin exact et sorte `path`/`raster` conforme à `kind`, ordre de la demande, 2 à 5 fichiers ; questions ambiguës et d'absence qui nomment les bons fichiers, MNT absent ni listé ni ouvert ; les sept têtes de verbe vues).
- Vérification : `cargo test -p cassini-training --locked` vert (208 + 5 + 1 + 2 + 8 tests), clippy `-D warnings` sans remarque, `cargo fmt --all --check` vert.
- Régénération (graine 1, `--count 8600`) faite deux fois : fichiers identiques à l'octet (sha256 `b7601e3f75be645ed681b176d9c70140255ab0bc33d9806d945356a4a07d1f24`). Résumé : `ouvrir_fichier_liste` 45 gardés, 0 écarté, 0 doublon (plus quelques-uns emballés par `gros_projet`) ; `ouverture` 54 ; `gros_projet` 2 127 gardés, 83 écartés (écarts « couche utile montrée réduite » d'autres familles, préexistants). L'ajout d'une famille décale le tirage de tout le jeu, comme toute famille neuve.
- Non fait (hors périmètre) : aucun ré-entraînement ni essai réel du modèle.

## Plan Change Log

## Review Triage Log

Relecture `quick`, 2026-12-04, sur un échantillon de neuf exemples engendrés (graine 1) : désignation par un mot, GeoTIFF en `raster` (`.tif` et `.tiff`), deux fichiers dans l'ordre de la demande, chemins recopiés de `unloaded_files`. Verdicts : 1 low.

- low, reject — une tuile ambiguë peut associer un point cardinal et une année (`mnt_ouest`, `mnt_2019`) : tournure un peu artificielle, attendu juste (question qui nomme les deux).

## Verification

**Commands:**
- `cargo test -p cassini-training --locked`, `cargo clippy -p cassini-training --all-targets --locked -- -D warnings`, `cargo fmt --all --check` -- expected : verts.
- `cargo run -p cassini-training --release -- --seed 1 --count 8600 --out <f>` deux fois -- expected : fichiers identiques.

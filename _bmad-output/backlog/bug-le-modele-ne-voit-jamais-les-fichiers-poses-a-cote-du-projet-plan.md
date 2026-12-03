---
title: 'Le modèle voit les fichiers de données posés à côté du projet'
type: 'bugfix'
ticket: '11'
created: '2026-12-03'
status: 'built'
baseline_revision: '8c17dd8865f5364deb25eb86032bb0499db41e10'
route: 'full'
route_source: 'auto'
risk: 'high'
review: 'thorough'
review_source: 'pinned'
lenses_ran: ['quick', 'edge-case-hunter', 'verification-gap']
review_loop_iteration: 0
context:
  - '{project-root}/_bmad-output/initiative-cassini-mvp/architecture-noyau-et-facade-qgis/architecture-noyau-et-facade-qgis.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** La vue d'inventaire montrée au modèle local porte toujours `unloaded_files: []`, alors que l'entraînement n'autorise un `layer.add` que sur un chemin de `unloaded_files` (`training/src/lib.rs`, « fichier absent ») : pour « ajoute les limites des cantons », le modèle ne peut qu'inventer un chemin.

**Approach:** Le noyau (pas l'extension) liste, en lecture seule et bornée, les fichiers de données du dossier du projet et remplit `unloaded_files` de la vue du modèle avec des chemins relatifs au projet ; un garde-fou d'AD-23 change en question tout `layer.add` dont le fichier n'est ni montré au modèle ni écrit dans la demande.

- Decision (2026-12-03, par délégation du propriétaire) : lister plutôt que retirer les listes de l'entraînement. Raisons : (1) l'entraînement n'accepte un chemin que s'il est dans `unloaded_files`, la liste rend donc le produit conforme au modèle déjà livré, sans ré-entraînement ; retirer les listes demandait un ré-entraînement et ôtait la fonction ; (2) le noyau lit déjà le disque à côté du projet (`work_files`, dossier `<projet>.cassini/`), l'extension reste sans logique (CLAUDE.md §2.7) ; (3) AD-9 : chemins relatifs au dossier du projet, séparateurs POSIX, jamais de chemin absolu montré ; (4) AD-14 : lecture du disque local seulement ; la liste ne va qu'au modèle local, dans le processus : `project.inventory` brut (IA externe, AD-29) et journal inchangés, rejeu non touché (l'inventaire n'est pas journalisé) ; (5) taille de l'invite (5.49) : au plus 5 fichiers (l'entraînement en montre 0 à 2), chacun compté dans les budgets existants de la vue (`within_budget_by_batches`, `SORTED_BUDGET_CHARS`), qui retirent des résultats pour leur faire place.
- Decision (2026-12-03) : bornes de la liste — dossier du projet et ses sous-dossiers jusqu'à 3 niveaux ; au plus 5 000 entrées lues ; entrées triées par nom (ordre stable) ; ni entrée cachée (`.`), ni dossier `*.cassini`, ni lien symbolique ; extensions lues par `layer.add` ou `data.convert_raster` : vecteur `gpkg`, `shp`, `geojson`, `parquet`, `csv` ; raster `tif`, `tiff`, `asc`, `img`, `jp2`, `vrt` (casse ignorée) ; un fichier déjà ouvert (même chemin qu'une `source` raster, ou même nom de fichier qu'une `source` vecteur, casse ignorée) n'est pas listé ; chemin de plus de 200 caractères écarté. Au plus 5 fichiers montrés : d'abord ceux dont le chemin partage un mot avec la demande (plus de mots en tête), puis l'ordre des chemins.
- Decision (2026-12-03) : le garde-fou vit dans le noyau, appliqué par `plan.propose` (session QGIS) au plan composé, comme question à provenance `guard` ; il ne contrôle que `layer.add` (`path`, `table`, `raster`), pas une référence `step:`.

## Boundaries & Constraints

**Always:** chemins relatifs au dossier du fichier de projet, séparateurs `/` ; lecture seule ; aucune dépendance ajoutée ; forme d'une entrée identique à l'entraînement `{"path", "kind": "vector"|"raster"}` ; dossier illisible, absent ou sans projet : liste vide, jamais une erreur.

**Never:** aucun changement de l'extension QGIS ni de `project.inventory` brut ; aucun chemin absolu dans la vue ni dans la question ; aucun changement du journal ni du rejeu ; aucun entraînement lancé ; aucun changement du tirage du générateur.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Fichier non ouvert | `donnees/limites_cantons.gpkg` à côté du projet, non ouvert | `unloaded_files` contient `{"path":"donnees/limites_cantons.gpkg","kind":"vector"}` | — |
| Fichier ouvert | `communes.gpkg` ouvert (source `communes.gpkg`) | absent de la liste | — |
| Dossier de travail | `projet.cassini/1-analysis.buffer.gpkg` | absent | — |
| Trop de fichiers | 40 fichiers, demande « limites des cantons » | 5 au plus, `limites_cantons` en tête | — |
| Pas de projet | session sans projet | `unloaded_files: []` | — |
| Chemin inventé | plan `layer.add {"path":"cantons.gpkg"}`, ni montré ni écrit | question `guard` qui demande le fichier | plan non gardé |
| Chemin écrit | « ouvre data/x.gpkg », plan sur `data/x.gpkg` hors liste | plan gardé | — |

</frozen-after-approval>

## Code Map

- `core/src/agent_inventory.rs` -- `agent_inventory` (l. ~576) pose `unloaded_files: []` ; doc de module (l. 12). `WorkFile`, budgets. Ajouter un sous-module comme `sorted_view`.
- `core/src/agent_inventory/sorted_view.rs` -- `sorted_view_learned` copie `unloaded_files` de l'inventaire et le compte dans sa taille ; `words`/`fold` (privés, l. ~507) : normalisation des mots, à rendre `pub(super)` pour la correspondance avec la demande.
- `core/src/serve/plans.rs` -- `Snapshot` (l. 389) et ses deux constructions (l. 139 `read_view_for_warmup`, l. 284 `propose`) ; `Snapshot::view` ; fin de `propose` (l. ~305-340) où appliquer le garde-fou avant la restitution des identifiants. `work_files`/`files_in` : précédent de lecture du disque.
- `core/src/journal/mod.rs` -- `Session` a `project_dir` privé (l. 158) : ajouter un accesseur.
- `core/src/attribute_guard.rs` -- modèle d'un garde-fou pur (`Plan::Question{source: Guard}`), à imiter dans un nouveau `core/src/file_guard.rs` ; `core/src/lib.rs` le déclare.
- `training/src/lib.rs` (l. ~160) -- règle apprise : `path` d'un plan ∈ `unloaded_files` ou `step:`. Ne pas changer.
- `training/src/inventories.rs` (l. ~2910) -- commentaire « l'extension ne parcourt pas le disque et `unloaded_files` est vide » devenu faux.
- `docs/entrainement-du-modele.md` (l. ~1712-1724) -- « `unloaded_files` vaut toujours `[]` ».
- `core/examples/comparer_terrain.rs` -- précédent d'exemple de développement.

## Tasks & Acceptance

**Execution:**
- [x] `core/src/agent_inventory/project_files.rs` -- `DataFile {path, kind}`, `data_files(project_dir) -> Vec<DataFile>` (parcours borné), `with_unloaded_files(learned, &files, request) -> Value` (retire les ouverts, classe, plafonne à `MAX_UNLOADED_FILES = 5`) ; tests sur dossier temporaire et purs -- liste bornée et testée sans QGIS.
- [x] `core/src/agent_inventory.rs` -- déclarer le module, réexporter, corriger la doc du module et le commentaire d'`agent_inventory`.
- [x] `core/src/journal/mod.rs` -- `pub fn project_dir(&self) -> &Path`.
- [x] `core/src/serve/plans.rs` -- `Snapshot.data: Vec<DataFile>` lu à côté des `files` ; `view()` remplit `unloaded_files` pour la demande ; garde-fou appliqué au plan final (première composition ou redemande) ; test de bout en bout dans `core/src/serve/tests.rs` (dossier temporaire, faux compositeur : la vue reçue porte le fichier ; plan inventé → question `guard`).
- [x] `core/src/file_guard.rs` -- `guard_files(plan, inventory, request) -> Plan` et tests (montré, écrit dans la demande, nom de fichier écrit, `step:`, inventé).
- [x] `core/examples/vue_du_modele.rs` -- lit un inventaire brut (JSON), un chemin de projet et une demande, imprime la vue du modèle -- sert la sonde QGIS.
- [x] `qgis-plugin/tests/probe_unloaded_files.py` -- sous QGIS réel : dossier de projet avec une couche ouverte, `donnees/limites_cantons.gpkg` non ouvert, un résultat dans `projet.cassini/` ; écrit l'inventaire brut lu par l'extension.
- [x] `training/src/inventories.rs`, `docs/entrainement-du-modele.md` -- commentaires et doc alignés (le noyau liste, au plus 5).

**Acceptance Criteria:**
- Given la reproduction du ticket, when la vue du modèle est composée, then elle montre `donnees/limites_cantons.gpkg` dans `unloaded_files` et aucun chemin absolu.
- Given un plan `layer.add` sur un fichier ni montré ni écrit, when `plan.propose` le reçoit, then la réponse est une question à provenance `guard` et aucun plan n'est gardé.

## Implementation Notes

- Le garde-fou s'applique dans `plan.propose` avant la retraduction des identifiants et avant `verify` : un `layer.add` inventé rend la question même si l'extension n'annonce pas `layer.add`.
- Sans vue montrée (compositeur qui ne lit pas l'inventaire), rien n'est connu : seul un fichier écrit dans la demande passe.
- La question réduit un chemin absolu écrit par le modèle à son nom de fichier (AD-9).
- Un fichier écrit dans la demande compte comme nom entier : ni lettre, chiffre, `_`, `-` ou `.` collé avant ou après.
- `vue_du_modele` ne lit ni dossier de travail ni journal : une couche de résultat ouverte y compte comme couche de l'utilisateur (sans effet sur `unloaded_files`).
- Hors champ : `cassini plan` (crate `cli`) et les mesures de `ai/tests` composent encore avec `unloaded_files: []` (crates non construites ici, plan limité à `plan.propose`).

- Relecture (2026-12-03) : 8 correctifs appliqués (ponctuation après un nom écrit, `./` et segments vides, URI `file://`, `~` et `..` réduits au nom dans la question, raster ouvert de source nue, doc du plafond d'entrées, dossier temporaire d'un test, parent vide de l'exemple, test de la vue triée avec fichiers).
- Vérification (2026-12-03) : `cargo test -p cassini-core` 1175 verts (1 ignoré) ; `cargo test -p cassini-training` 219 verts ; clippy (core, training) et `cargo fmt --check` propres ; extension 1233 tests OK, `check_extension.py` propre. Sonde sous QGIS 3.44.15 (`probe_unloaded_files.py`) réussie : inventaire brut sans fichier non ouvert ; `vue_du_modele` sur cet inventaire montre `unloaded_files: [{"kind":"vector","path":"donnees/limites_cantons.gpkg"}]`, ni `communes.gpkg` ouvert ni le résultat de `projet.cassini/`, aucun chemin absolu.

## Plan Change Log

## Review Triage Log

### Passe 1 (2026-12-03) — lentilles quick, edge-case-hunter, verification-gap

Décomptes : high 0, medium 3, low 9, false 5, maybe-false 1.

| # | Lentille | Constat | Verdict | Route | Preuve / action |
|---|---|---|---|---|---|
| 1 | quick, edge | `written_in` : un nom suivi d'un point final (« Ouvre data/x.gpkg. ») est jugé collé | medium | patch | `.` compte comme jointure ; le chemin écrit devient une question `guard`. Point joignant seulement devant un alphanumérique, test ajouté. |
| 2 | verif | Aucun test d'`unloaded_files` non vide dans la vue triée (au-dessus du seuil) | medium | patch | Les fixtures de `agent_inventory/tests.rs` ont toutes `[]` ; test ajouté sur une fixture au-dessus du seuil. |
| 3 | quick, edge, verif | Le plafond de 5 000 entrées se décompte dans l'ordre de `read_dir`, pas par nom, contrairement à la doc | medium | patch | Vrai (`walk` décompte avant le tri) ; n'agit qu'au-delà de 5 000 entrées. Doc corrigée : seul le sous-ensemble gardé est trié. |
| 4 | quick, edge | `shown_name` laisse passer `file:///…`, `~/…`, `..` dans la question (AD-9) | low | patch | Correction directe : ces formes réduites au nom de fichier, test étendu. |
| 5 | edge | `./donnees/x.gpkg` ou `//` refusé pour un fichier montré | low | patch | `normalized` ôte `./` et segments vides ; test. |
| 6 | edge | Raster ouvert dont la `source` retombe sur le nom seul : listé de nouveau | low | patch | `raster_source` rend le nom seul hors du dossier du projet ; exclusion aussi par nom quand la source n'a pas de `/`. |
| 7 | quick, edge | `vue_du_modele projet.qgz` : `parent()` vaut `Some("")`, liste vide en silence | low | patch | Parent vide lu comme `.`. |
| 8 | quick | Test `a_missing_folder_gives_no_file` laisse un dossier temporaire | low | patch | Dossier supprimé en fin de test. |
| 9 | quick, edge, verif | Garde-fou : `layer.add` sur le fichier d'une couche déjà ouverte non détaillée (index de la vue triée, `|layername=`, autre dossier) devient une question | low | rejeté | Rouvrir une couche déjà ouverte est rare ; l'issue est une question, jamais un plan faux ; corriger demande de passer l'inventaire complet au garde-fou. |
| 10 | quick, edge | Sans vue lue (`shown` à `None`) ou sans projet enregistré, tout `layer.add` non écrit devient une question | false | rejeté | Sans liste, le modèle ne voit aucun fichier : la question qui demande le fichier est l'issue attendue par le ticket (« ou une question qui demande le fichier »). Le compositeur réel lit toujours l'inventaire. |
| 11 | edge | Un dossier `.git` ou cache épuise le budget | false | rejeté | Les dossiers cachés ne sont pas parcourus : leur entrée compte pour 1, leur contenu n'est jamais lu (`walk`, test `.cache/`). |
| 12 | edge | Extensions `.json`, `.fgb`, `.kml` absentes | false | rejeté | `layer.add` ne déclare que `.gpkg`, `.shp`, `.geojson`, `.parquet`, `.csv` et GeoTIFF (`commands/layer_add.rs`) ; la liste suit la commande. |
| 13 | edge | `restore_text` réécrit un nom de fichier qui égale un identifiant court | false | rejeté | Les identifiants courts sont `nom_<4 hex>` de couches montrées ; un nom de fichier avec extension (`x.gpkg`) n'en égale aucun. |
| 14 | edge | Vecteur ouvert `a/communes.gpkg` masque `b/communes.gpkg` | low | rejeté | Règle décidée au plan : la `source` vecteur ne porte que le nom ; masquer est le choix prudent. |
| 15 | edge | Couche sortie de la vue par le budget (`left_out`), rouverte : question | low | rejeté | Rare ; issue honnête (question). |
| 16 | edge | Le garde-fou ne contrôle ni `data.convert_raster` ni `geocode.ban` | low | defer | Hors de l'intention figée (`layer.add` seul) ; noté au travail différé. |
| 17 | edge | Sonde : argument qui nomme un fichier existant, QGIS ne sort pas | low | rejeté | Usage manuel du développeur, sortie en erreur visible. |
| 18 | edge | Parcours synchrone sur partage réseau ou OneDrive à chaque proposition | maybe-false | defer | Non mesuré ; à trancher par une mesure de `data_files` sur un partage réseau (medium si lent). |

## Design Notes

Correspondance avec la demande : mots de `words(request)` comparés aux mots de `words(path sans extension)` ; score = nombre de mots communs. Garde-fou : un fichier est connu s'il est dans `unloaded_files` montré, s'il égale une `source` de couche montrée, ou si son nom de fichier (dernier segment, casse ignorée) figure dans la demande. Question : « Je ne trouve pas le fichier « X » à côté du projet. Quel fichier faut-il ouvrir ? Écrivez son chemin, relatif au dossier du projet. »

## Verification

**Commands:**
- `cargo test -p cassini-core` -- vert
- `cargo clippy -p cassini-core --all-targets -- -D warnings` et `cargo fmt --check` -- sans avertissement
- `cargo test -p cassini-training` -- vert (commentaires seulement)
- `python3 -m unittest discover -s qgis-plugin/tests` et `python3 qgis-plugin/tests/check_extension.py` -- verts

**Manual checks (if no CLI):**
- Sonde QGIS 3.44.15 puis `cargo run -p cassini-core --example vue_du_modele` : la vue porte le fichier non ouvert, sans le résultat ni la couche ouverte.

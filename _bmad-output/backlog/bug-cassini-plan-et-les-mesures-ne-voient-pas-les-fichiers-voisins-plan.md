---
title: 'cassini plan et les mesures composent avec les fichiers voisins et le garde-fou des fichiers, comme plan.propose'
type: 'bugfix'
ticket: '18'
created: '2026-12-04'
status: 'built'
baseline_revision: '038f3f8eca9b3fd2442f8ad3c4b28d91b777c05c'
route: 'full'
route_source: 'auto'
risk: 'medium'
review: 'quick'
review_source: 'pinned'
lenses_ran: ['quick']
review_loop_iteration: 0
context: []
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** `plan.propose` montre au modèle les fichiers de données voisins du projet (`unloaded_files`, filtrés, triés par la demande, bornés à 5) et passe le plan final au garde-fou des fichiers (`guard_files`). `cassini plan` et le banc des mesures du vrai modèle ne lisent pas ces fichiers : ils recopient tel quel ce que l'inventaire déclare. Ils n'appliquent pas non plus ce garde-fou. Une même phrase peut donc donner un plan différent dans le panneau et dans une mesure.

**Approach:** Le noyau offre une seule fonction publique qui construit la vue d'un projet sans journal, fichiers voisins compris, et `plan.propose` la partage. `cassini plan` prend `--project <fichier.qgz>`, lit les fichiers voisins du dossier de ce projet et passe le plan au garde-fou des fichiers. Le banc des mesures tire ses fichiers de la clé `unloaded_files` de l'inventaire de la barre, les fait passer par le même filtre, le même ordre et la même borne, et note le plan après le garde-fou. Un test sans modèle vérifie que les trois chemins rendent la même vue et le même plan gardé.

## Boundaries & Constraints

**Always:** chemins relatifs au projet seulement, jamais absolus, dans la vue et les messages (AD-9). Lecture seule et bornée des fichiers voisins, par `data_files`, comme au bug 11. Le garde-fou s'applique au plan final, avant la retraduction des identifiants courts, comme dans `plan.propose`.

**Never:** aucun changement du modèle, du prompt, de l'entraînement, de l'extension, de `project.inventory`, du journal ou du rejeu. Aucun changement des réponses attendues des barres, sauf une phrase dont l'attendu supposait l'absence des fichiers, nommée dans les notes. Pas de redemande élargie (5.48) ni de complétion des conversions (11.22) dans `cassini plan` : hors de ce ticket (Decision du 2026-12-04). Sans `--project`, `cassini plan` ne lit aucun dossier.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Fichier voisin | `cassini plan "Ouvre les limites des cantons" --inventory i.json --project d/p.qgz`, `d/limites/cantons.geojson` non ouvert | la vue montre `limites/cantons.geojson` dans `unloaded_files` | aucune |
| Fichier inventé | plan du modèle qui ouvre `inconnu.gpkg`, ni montré ni dans la phrase | question `"source": "guard"` sur `out`, code 0 | aucune |
| Sans `--project` | inventaire qui déclare `unloaded_files` | liste montrée comme aujourd'hui, garde-fou appliqué à la vue montrée | aucune |
| Projet introuvable | `--project` vers un fichier absent | dossier illisible : liste vide, comme `data_files` le fait | aucune erreur |
| Option répétée | `--project` donné deux fois | usage affiché, code 2, comme les autres options | message d'usage |
| Barre de mesure | inventaire avec 5 fichiers dont l'ordre diffère de celui de la demande | fichiers triés par la demande comme dans `plan.propose` | aucune |

</frozen-after-approval>

## Code Map

- `core/src/agent_inventory/project_files.rs` -- `DataFile`, `data_files(project_dir)`, `with_unloaded_files(learned, files, request)` (filtre des fichiers déjà ouverts, tri par mots de la demande, borne `MAX_UNLOADED_FILES` = 5). À réutiliser tels quels ; ajouter `declared_data_files(learned: &Value) -> Vec<DataFile>`, qui lit `unloaded_files` (`path`, `kind` `vector` ou `raster`, autre sorte ignorée).
- `core/src/agent_inventory.rs` -- `sorted_view_learned(...)`, `ModelInventory`, `ShortIds`. Ajouter `fresh_view(learned, data: &[DataFile], request) -> (ModelInventory, ShortIds)` : `sorted_view_learned(with_unloaded_files(learned, data, request), &[], &HashSet::new(), &LastPlan::default(), request, &[], &ViewLimits::default())`.
- `core/src/serve/plans.rs` -- `Snapshot::view` (l. ~434) : la vue du canal avec journal. Ne pas changer son comportement. Test de cohérence : un `Snapshot` sans fichiers de travail, sans intermédiaires, sans dernier plan rend la même vue que `fresh_view`.
- `core/src/file_guard.rs` -- `guard_files(plan, inventory, request)`, déjà public. À réutiliser.
- `cli/src/lib.rs` -- `plan(...)` (l. ~738) analyse ses options. Ajouter `--project`. `shown_view(inventory, request)` (l. ~808) passe par `fresh_view`, avec `data_files(dossier du projet)` quand `--project` est donné, et sans `with_unloaded_files` sinon, pour garder la liste déclarée telle quelle. Appliquer `guard_files(plan, &view.inventory, request)` avant `restored`. Mettre à jour `USAGE` (l. 28) et la doc de `plan` (l. ~731). Tests de la CLI dans le module `tests` du même fichier (modèle : `a_guard_question_is_printed_with_its_source`, l. ~1575).
- `ai/tests/common/mod.rs` -- `shown_view` (l. ~69) passe par `fresh_view(learned, &declared_data_files(&learned), request)`. `restored(composed, ids)` (l. ~95) : ajouter une variante `guarded_restored(composed, view, request, ids)` qui applique `guard_files` puis retraduit. Garder `CASSINI_TEST_FULL_IDS` inchangé.
- Appels de `common::restored` dans `ai/tests/*_reel.rs` (une dizaine de fichiers, 1 à 2 appels chacun) : passer à la variante gardée, avec la vue et la phrase déjà en main. `known()` (l. ~192) lit toujours `unloaded_files` de l'inventaire : ne pas le changer.

## Tasks & Acceptance

**Execution:**
- [x] `core/src/agent_inventory/project_files.rs` -- ajouter `declared_data_files`, avec tests (clé absente, sorte inconnue ignorée) -- source unique pour le banc et `cassini plan` sans projet.
- [x] `core/src/agent_inventory.rs` -- ajouter `fresh_view`, avec un test sur un inventaire à fichiers déclarés -- la vue d'un projet sans journal en un seul endroit.
- [x] `core/src/serve/plans.rs` (tests du module `serve`) -- test de cohérence `Snapshot::view` contre `fresh_view`, et le garde-fou sur la même vue -- critère 4 du ticket.
- [x] `cli/src/lib.rs` -- `--project`, vue par `fresh_view`, `guard_files`, `USAGE` ; tests : fichier voisin montré, fichier inventé devenu question `guard`, `--project` répété refusé, sans `--project` liste inchangée -- critères 1 et 2.
- [x] `ai/tests/common/mod.rs` et les appels de `ai/tests/*_reel.rs` -- vue par `fresh_view` et fichiers déclarés, plan noté après le garde-fou -- critère 3.
- [x] `ai/tests/vue_des_essais.rs` (test sans modèle) -- vérifier que la vue d'une barre à fichiers déclarés est celle de `plan.propose` -- critère 3, sans modèle.
- [x] `docs/couverture-phrases-reelles.md` ou la doc de `cassini plan` qui cite son usage -- mentionner `--project`.

**Acceptance Criteria:**
- Given un même inventaire, une même liste de fichiers et une même phrase, when la vue et le garde-fou passent par `plan.propose`, `cassini plan` et le banc, then les trois vues et les trois plans gardés sont égaux (test sans modèle).
- Given les suites `cassini-core`, `cassini`, `cassini-ai` et `cassini-training`, when elles tournent sans modèle, then elles sont vertes, et chaque nouveau test échoue sur `038f3f8`.

## Design Notes

`fresh_view` n'est pas une nouvelle règle : c'est l'appel que `cassini plan` et le banc font déjà, plus `with_unloaded_files`. Le canal garde son `Snapshot::view`, plus riche (journal, intermédiaires, dernier plan). Le test de cohérence fixe le cas où ces entrées sont vides.

## Review Triage Log

Relecture `quick`, 2026-12-04. Verdicts : 1 medium, 4 low, 3 false.

- medium, patch — `plan.propose` n'appelait pas la fonction partagée : `Snapshot::view` et `fresh_view` écrivaient chacun l'appel, contre l'Approach (« `plan.propose` la partage »). Une fonction `pub(crate)` commune est appelée par les deux.
- low, patch — le test du banc comparait `fresh_view` à une copie écrite à la main du même appel, donc vrai par construction : la copie est retirée, la comparaison se fait à `fresh_view`. Les trois chemins sont liés par trois tests (canal, CLI, banc) contre la même fonction ; aucun test unique ne peut appeler la CLI depuis `ai/tests`.
- low, patch — la doc de `common::shown_view` taisait l'exception `CASSINI_TEST_FULL_IDS` : une phrase ajoutée.
- low, patch — le contrôle « aucun chemin absolu » du test CLI ne voyait rien sous Windows (barres obliques inverses échappées en JSON) : chaque chemin de `unloaded_files` est vérifié relatif.
- low, patch — une ligne de la doc de `plan` dépassait 100 colonnes : rewrappée.
- false — « sans `--project`, `cassini plan` et le banc montrent des vues différentes » : c'est le comportement décidé (Decision du ticket, 2026-12-04, et matrice : « liste montrée comme aujourd'hui »). Pour rejouer une barre à l'identique, passer `--project`.
- false — « la question du garde-fou du banc n'a pas ses identifiants courts retraduits » : `guard_files` ne cite qu'un chemin de fichier, jamais un identifiant de couche (`core/src/file_guard.rs`).
- false — « le README n'est pas mis à jour » : il le sera à la fusion, avec la liste « En cours ».

## Verification

**Commands:**
- `cargo test -p cassini-core -p cassini-ai -p cassini -p cassini-training --locked` -- expected : vert.
- `cargo clippy -p cassini-core -p cassini-ai -p cassini -p cassini-training --all-targets --locked -- -D warnings`, `cargo fmt --all --check` -- expected : propres.
- `cassini plan "Ouvre les limites des cantons" --inventory <i.json> --project <d/p.qgz>` avec le modèle installé -- expected : un `layer.add` sur `limites/cantons.geojson` (essai réel, sous Windows, après installation).

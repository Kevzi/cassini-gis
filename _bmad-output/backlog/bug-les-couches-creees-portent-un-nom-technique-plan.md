---
title: "Les couches créées par une demande portent un nom lisible, composé par le noyau"
type: 'bugfix'
ticket: '12'
created: '2026-12-03'
status: 'built'
baseline_revision: '5339852453714170e88cbd9779e93e8ce977b32b'
route: 'full'
route_source: 'auto'
risk: 'high'
review: 'thorough'
review_source: 'pinned'
lenses_ran: ['quick', 'edge-case-hunter', 'verification-gap']
review_loop_iteration: 0
context: []
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Chaque couche créée par une demande s'appelle comme son fichier de sortie (« 15-terrain.slope », « 4-analysis.select_by_attribute ») : dans l'arbre des couches et la légende, l'utilisateur ne sait plus ce qu'elle montre.

**Approach:** Le noyau compose un nom lisible en français d'après la commande, ses paramètres journalisés, son numéro d'étape et le nom des couches d'entrée de l'utilisateur ; il le passe au geste qui pose la couche, dans un champ caché réservé de l'ordre, jamais journalisé ; le geste l'applique. Le fichier garde son nom technique, le résultat journalisé ne change pas.

## Boundaries & Constraints

**Always:** le nom est décidé par le noyau seul (AD-5, AD-10) ; le fichier de sortie, les lignes du journal et le champ `name` des résultats (radical du fichier) restent identiques, donc le rejeu compare comme avant (AD-11) ; le rejeu pose les mêmes noms, recomposés de la même façon ; un nom impossible à composer (inventaire illisible, paramètre de forme inattendue) retombe sur une forme plus courte, jamais sur une erreur ; chaque nom finit par « (étape N) ».

**Never:** aucun nom calculé dans l'extension ; aucune ligne de journal ajoutée ; aucun changement de schéma de paramètres de commande ; ne pas renommer une couche de l'utilisateur (`layer.add`).

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Pente | `terrain.slope {dem, unit: percent}` étape 15 | couche « Pente (%) (étape 15) », fichier `15-terrain.slope.tif` | — |
| Sélection | `select_by_attribute` sur « Routes », `largeur gte 5.5`, étape 4 | « Routes : largeur ≥ 5,5 (étape 4) » | — |
| Tampon | `buffer` 5 km sur « Gares » | « Zones à moins de 5 km de Gares (étape N) » | — |
| Entrée produite | entrée `step:3` ou couche posée à l'étape 3 | le nom cite « étape 3 » | — |
| Inventaire illisible | extension sans `project.inventory` | nom sans nom de couche (« Zones à moins de 5 km (étape N) ») | silencieux |
| Rejeu | journal d'avant ou d'après ce correctif | mêmes résultats comparés, couches nommées par le noyau | — |

</frozen-after-approval>

## Code Map

- `core/src/journal/mod.rs` -- `call_logged` (ouverture dictée `layer.open_raster`/`open_vector`, l. ~395), `call_step` (`exec` après `resolve_call`, où l'inventaire caché est déjà inséré, l. ~905) : y poser le nom caché.
- `core/src/journal/replay.rs` -- boucle de rejeu (`router.call(id, exec)`, l. ~533) : même nom recomposé depuis la ligne (et, pour une ouverture `out:k.n`, depuis la ligne k).
- `core/src/exec.rs` -- `Router::call` valide les paramètres par désérialisation (`deny_unknown_fields`) : ôter le champ caché avant, le rendre au seul exécutant QGIS.
- `core/src/registry.rs` -- `ORDERS_FIELD` (précédent d'un champ caché hors schéma, côté résultat) : y déclarer `LAYER_NAME_FIELD`.
- `core/src/focus.rs` -- `bounded_to`, `MAX_LABEL`, `short_title` : à réutiliser pour borner et replier.
- `qgis-plugin/cassini_qgis/raster_output.py`, `vector_output.py`, `analysis.py` (`_load`, l. ~2594) -- posent la couche nommée du radical ; prendre `params["layer_name"]` s'il est une chaîne non vide, rendre toujours `name` = radical.
- `qgis-plugin/cassini_qgis/summary.py` -- `_out_layer` et voisins citent `result["name"]` : préférer le nom vivant de `layer_id` (affichage seul), repli sur `name`.
- `qgis-plugin/cassini_qgis/layout_export.py` -- `OUTPUT_LABEL` ne touche que les noms de fichier ; rien à changer.
- `docs/canal-local.md` -- documenter le champ réservé de `order.execute`.

## Tasks & Acceptance

**Execution:**
- [x] `core/src/layer_name.rs` (nouveau, déclaré dans `lib.rs`) -- `compose(registry, id, params, step, names)` : une forme française par commande qui crée une couche (raster ouvert, vecteur délégué, GeoJSON du noyau), valeurs en écriture française (virgule décimale, ≥, ≤), noms d'entrée bornés, suffixe « (étape N) » ; repli : titre court de la commande -- le nom vit au noyau.
- [x] `core/src/registry.rs`, `core/src/exec.rs` -- `LAYER_NAME_FIELD = "layer_name"` ; `Router::call` l'ôte avant validation et le repasse au seul exécutant QGIS -- hors schéma, jamais journalisé.
- [x] `core/src/journal/mod.rs` -- calcul du nom avant la commande déléguée qui pose une couche et avant chaque ouverture dictée ; noms d'entrée lus à l'inventaire hors journal, seulement si un paramètre désigne une couche de l'utilisateur, toute erreur ignorée -- même chemin pour les deux.
- [x] `core/src/journal/replay.rs` -- même nom au rejeu.
- [x] gestes Python (3 fichiers) + `summary.py` -- appliquer le nom ; phrases du panneau sur le nom vivant.
- [x] tests : `layer_name` (un cas par commande qui crée une couche, cas dégradés), session (champ caché passé, ligne de journal inchangée), rejeu (nom repassé, résultat comparé identique), Python (geste nommé, `name` = radical, champ absent = radical).
- [x] `docs/canal-local.md` -- champ réservé.

**Acceptance Criteria:**
- Given un projet sous QGIS réel, when pente, sélection, tampon, champ de vision et décompte sont exécutés, then l'arbre des couches montre des noms lisibles finissant par « (étape N) » et les fichiers gardent leur nom technique.
- Given le PDF de `probe_pdf_charge.py`, when il est rendu, then la légende est lisible et toutes les sondes PDF restent OK.

## Implementation Notes

- `core/src/layer_name.rs` : `compose(registry, id, params, step, names)` et `InputNames`
  (noms de l'inventaire par id, étape productrice par id de couche). Une forme par commande qui
  pose une couche (terrain, raster, analyses, réseau, `data.reproject`, `data.convert_raster`,
  `raster.reproject_work`) ; entrée produite citée « l'étape k » (repère `out:k.n`, `step:k`, ou
  couche posée à l'étape k) ; nom d'entrée borné à 40 caractères, corps à 80, puis « (étape N) » ;
  repli `focus::short_title` (rendu `pub(crate)` : `bounded_to`).
- Qui reçoit le nom (`journal::layer_name_of`, partagé session/rejeu) : une ouverture dictée d'un
  repère `out:k.n` (nommée d'après la ligne `k` et son étape `k`), et une commande déléguée qui
  écrit une sortie **et dont le schéma de résultat porte `layer_id`** (critère retenu au lieu de
  l'extension `.gpkg` : `data.convert` en `gpkg` n'ajoute aucune couche).
- Inventaire : lu seulement si un `layer_id`/`…_layer_id` cite une couche de l'utilisateur ; une
  lecture déjà faite dans l'étape (système de calcul d'un tampon, mise en forme) est reprise
  (`Session::step_inventory`), sinon un `project.inventory` de plus, erreur ignorée. Au rejeu, les
  lignes et les paramètres sont passés par la table `bound` (ids d'origine → neufs) avant
  composition, pour que les couches rejouées et `layer.add` rejoués se reconnaissent.
- Tests existants ajustés (lectures d'inventaire en plus, toutes pour nommer) : quatre tests du
  système de calcul au rejeu (`reads` 0 → 1 ou 2, la valeur `work_epsg` relue reste vérifiée),
  `the_demo_plan_journals_its_focus…` (1 → 3), `several_results_read_the_inventory…` (1 → 3),
  `ZonalQgis` (répond à l'inventaire), et le plan de démo du canal (`serve/tests.rs` : lecture
  avant les étapes 1 à 3, noms attendus à l'exécution et au rejeu).
- Extension : `gestures.layer_label(params, radical)` ; `summary._Names.result_name` (nom vivant
  de `layer_id`, repli sur `name`), appliqué à la phrase et aux références d'étape.
- `probe_pdf_charge.py` : le décompte et le GeoJSON reçoivent un `layer_name` ; contrôles
  [bogue 12] ajoutés (nom posé, radical rendu, nom gardé à la légende).
- Après l'implémentation (2026-12-03) : formes reprises pour la lecture — entrée produite citée
  « résultat de l'étape k » (« du résultat de l'étape k »), intersection « X dans Y », plus proche
  « X : voisin le plus proche de Y », décompte « Nombre de X par Y » (exemple du propriétaire).
- Sonde `qgis-plugin/tests/probe_layer_names.py` sous QGIS 3.44.15 : pente, sélection, tampon,
  champ de vision (raster, comme le noyau), décompte posés par les vrais gestes avec les noms
  qu'assure `layer_name::tests::the_examples_of_the_ticket` ; arbre relevé, `RÉSULTAT : OK`. Le
  binaire du noyau ne se construit pas sous Windows ici : la chaîne noyau → geste est couverte par
  les tests du noyau (champ caché reçu par l'exécutant QGIS, session et rejeu) et la sonde par
  les gestes.
- `probe_pdf_charge.py` : `RÉSULTAT : OK`, `a4-portrait.png` regardé (légende « Champ de vision,
  rayon 12 km (étape 104) », « Nombre de villages par limites (étape 103) »).

## Plan Change Log

## Review Triage Log

Passe 1 (thorough : quick, edge-case-hunter, verification-gap) — high 0, medium 5, low 5, false 0, maybe-false 0 ; rejetés : 4.

| # | Lentille | Constat | Verdict | Route | Preuve / action |
|---|---|---|---|---|---|
| 1 | quick, edge, vgap | `layer_name` de l'appelant refusé sur les commandes de terrain, ôté en silence ailleurs ; `Router::call` acceptait le champ inconnu pour tout appelant (CLI, MCP sans projet) | medium | patch | `Router::call` strict de nouveau, `call_with_layer_name` réservé à la session et au rejeu ; refus `registry.invalid_params` au début de `call_step` ; test sur `analysis.select_by_attribute` |
| 2 | quick, edge | une annulation pendant la lecture d'inventaire du nom était avalée (`.ok()`), la commande partait quand même | medium | patch | `Cancelled` remonte (session : rien au journal ; rejeu : arrêt à l'étape), autres erreurs ignorées ; test session + rejeu |
| 3 | quick | un journal d'avant le correctif, avec un inventaire ou un `layer.describe` après une couche créée, divergeait au rejeu (nom lisible au lieu du radical) | medium | patch | seconde comparaison avec le radical à la place du nom des couches produites par le rejeu ; test qui échoue sans ce repli |
| 4 | vgap | aucune couverture d'une couche ouverte depuis `out:k.1` citée ensuite par son id | medium | patch | test `a_core_geojson_opened_then_buffered_is_cited_as_the_result_of_its_step` (session et rejeu) |
| 5 | quick | la sonde ne passe pas par le noyau ; le champ de vision y était un GeoJSON alors que le noyau écrit un `.tif` | medium | patch | champ de vision ouvert en raster par `layer.open_raster` ; noms de la sonde assurés par un test du noyau ; chaîne complète impossible ici sans binaire Windows (noté) |
| 6 | edge | nom de couche fait de ponctuation → citation vide | low | patch | `None` si borné à vide ; assertion |
| 7 | edge | valeur de filtre vide ou finie par « . » | low | patch | repli sur le titre court, nombre écrit par `french_number` ; assertions |
| 8 | edge | élision manquante devant À, Æ, Œ | low | patch | ajoutées à `of()` |
| 9 | edge | `docs/canal-local.md` : « sauf quand l'étape l'a déjà lu » faux au rejeu | low | patch | doc corrigée (session seulement ; annulation ; refus du champ de l'appelant ; repli des anciens journaux) |
| 10 | edge | `french_number` sur des valeurs extrêmes (> 1e302, -0, < 5e-7) | low | reject | distances et durées validées positives et réalistes ; correctif = garde ajoutée |
| 11 | edge | lecture d'inventaire pour une couche jamais citée (isochrone, plus court chemin) | low | reject | un aller-retour en plus, sans effet visible ; correctif = table par commande |
| 12 | edge | relecture du journal entier à chaque étape qui nomme (O(n²)) | low | reject | journaux de quelques dizaines de lignes ; correctif = cache |
| 13 | edge | une couche d'entrée renommée entre l'exécution et le rejeu donne un autre nom au rejeu | low | reject | voulu : le nom est un affichage, jamais journalisé ni comparé |

## Design Notes

Décisions (2026-12-03, questions ouvertes du ticket tranchées par l'agent, accord du propriétaire « oui lance les deux tickets ») :
- Decision: le libellé est calculé par le noyau et posé par l'extension (AD-5 : « aucune décision de nommage dans l'extension » ; AD-10 : « elle reçoit [le nom de couche] que le noyau lui donne »).
- Decision: transport par un champ réservé `layer_name` des paramètres de `order.execute`, hors schéma et hors journal, symétrique du champ caché `orders` des résultats : aucun schéma ne change, le journal non plus.
- Decision: le champ `name` des résultats reste le radical du fichier : il est journalisé et comparé au rejeu ; y mettre le libellé ferait diverger le rejeu des journaux existants.
- Decision: le numéro d'étape finit toujours le nom (« (étape N) ») : deux résultats de même forme restent distincts sans lire le projet, et le nom renvoie à la ligne du journal du panneau.

## Verification

**Commands:**
- `CARGO_TARGET_DIR=~/ct-linux cargo test -p cassini-core` -- vert
- `CARGO_TARGET_DIR=~/ct-linux cargo clippy -p cassini-core --all-targets -- -D warnings` ; `cargo fmt --check` -- sans avertissement
- `python3 -m unittest discover -s qgis-plugin/tests` ; `python3 qgis-plugin/tests/check_extension.py` -- vert

**Manual checks (if no CLI):**
- Sonde sous QGIS 3.44.15 réel : noms des couches créées dans l'arbre ; `probe_pdf_charge.py` rendu en PNG et regardé.

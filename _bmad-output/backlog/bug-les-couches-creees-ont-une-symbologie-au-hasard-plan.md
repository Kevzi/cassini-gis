---
title: "Les couches vecteur créées par une demande reçoivent un style par défaut composé par le noyau"
type: 'bugfix'
ticket: '13'
created: '2026-12-03'
status: 'built'
baseline_revision: 'e7572765e4be919a0eecc675717ed11872d36bfd'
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

**Problem:** Une couche vecteur créée par une demande (sélection, tampon, décompte par zone…) prend le symbole au hasard de QGIS : l'utilisateur doit la restyler pour lire la carte. Les rasters de résultat du noyau (pente, champ de vision…) ont déjà leur style dicté (`result_style`, bogue du fond noir) ; il faut le vérifier sous QGIS réel.

**Approach:** Comme le nom du bogue 12, le noyau compose un style par défaut d'après la commande (et ses paramètres) et le passe au geste qui pose la couche dans un second champ caché réservé de l'ordre, `layer_style`, jamais journalisé et recomposé au rejeu ; le geste l'applique avec le code de `layer.set_style`, sans rien décider. Un `layer.set_style` ultérieur le remplace.

## Boundaries & Constraints

**Always:** le style est décidé par le noyau seul (AD-5) et s'écrit en `StyleSpec` existant, sans changer sa forme (catalogue figé) ; journal, résultats, noms de fichiers et rejeu inchangés ; un style que QGIS ne peut appliquer (champ sans valeurs à classer, géométrie inattendue) laisse la couche dans son rendu d'avant (éclaircie du bogue 7), jamais une erreur de l'étape ; la carte reste lisible dessous (voile, opacité).

**Never:** aucun choix de couleur, de champ ou de classe dans l'extension ; aucune ligne `layer.set_style` ajoutée au journal pour ces styles ; aucun changement des styles de raster déjà dictés.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Sélection | `analysis.select_by_attribute` (aussi `intersect`, `nearest`) | mise en évidence : contour épais rouge sombre, remplissage orange vif | — |
| Zone | `analysis.buffer`, `isochrone`, `difference`, `dissolve` | voile bleu léger, contour bleu | — |
| Mesure par zone | `count_points_in_polygon`, `sum_line_lengths`, `raster.zonal_statistics`, `analysis.area` | dégradé jaune → rouge (Jenks, 5 classes) sur le champ de mesure, couche à 70 % d'opacité | champ sans valeurs à classer : rendu d'avant, étape réussie |
| Ligne | `network.shortest_path`, `terrain.least_cost_path`, `raster.contour`, `network.prepare` | trait coloré, épaisseur lisible | — |
| Points | `terrain.peaks` | points orange cerclés de noir | — |
| Autre | `data.reproject`, `raster.polygonize`, `analysis.join_table`… | aucun style passé : rendu d'avant | — |
| Style ensuite | `layer.set_style` sur la couche | le style dicté remplace le défaut | — |
| Rejeu | journal d'avant ou d'après | même style recomposé, résultats comparés identiques | — |

</frozen-after-approval>

## Code Map

- `core/src/layer_name.rs`, `core/src/journal/mod.rs` (`layer_name_of`, `call_step`), `core/src/journal/replay.rs`, `core/src/exec.rs` (`Router::call_with_layer_name`) -- chemin du bogue 12 (commande source d'une ouverture `out:k.n`, commande déléguée qui pose une couche) : y ajouter le style, sans second chemin.
- `core/src/registry.rs` -- `LAYER_NAME_FIELD` : y déclarer `LAYER_STYLE_FIELD = "layer_style"` (valeur `{"style": StyleSpec, "opacity"?: nombre}`).
- `core/src/style/spec.rs` (`StyleSpec`, `validate`), `core/src/style/table.rs` (`RAMPS`, `ramp`), `core/src/style/result.rs` (`RESULT_OPACITY` = 0,7, rasters ; ne pas toucher) -- composer depuis la table ; nouveau `core/src/style/layer.rs` (déclaré dans `style/mod.rs`).
- `qgis-plugin/cassini_qgis/analysis.py` -- champs de mesure écrits : `_COUNT_FIELD` `NUMPOINTS`, `_LENGTH_FIELD` `length_m`, `_ZONAL_PREFIX` + `mean` = `_mean`, surface `area_m2` / `area_ha` ; `_load` (après `load_output`) applique le style.
- `qgis-plugin/cassini_qgis/vector_output.py` -- `_open` après `add_vector` applique le style.
- `qgis-plugin/cassini_qgis/style_gestures.py` -- `SetStyleGesture._open` : extraire l'application (`normalize_style`, contrôles géométrie/champ, `apply_*`, `apply_visibility`) en une fonction réutilisable ; `_plain_vector` remet l'opacité de couche à 1, poser l'opacité de l'enveloppe après.
- `fixtures/style-cases.json` -- précédent de fichier partagé lu des deux côtés ; nouveau `fixtures/result-fields.json` pour les champs de mesure.
- `docs/canal-local.md` -- documenter `layer_style` à côté de `layer_name`.

## Tasks & Acceptance

**Execution:**
- [x] `core/src/style/layer.rs` -- `default_style(id, params) -> Option<Value>` (enveloppe `{style, opacity?}`), table par commande de la matrice, `StyleSpec::validate` vert ; champs de mesure en constantes, comparées à `fixtures/result-fields.json` par un test -- le style vit au noyau.
- [x] `core/src/registry.rs`, `core/src/exec.rs` -- `LAYER_STYLE_FIELD` ; le routeur passe nom et style cachés, ajoutés après validation, à l'exécutant QGIS seul ; refusés de l'appelant comme `layer_name`.
- [x] `core/src/journal/mod.rs`, `replay.rs` -- composé et passé sur le même chemin que le nom (session et rejeu).
- [x] `qgis-plugin/cassini_qgis/style_gestures.py` -- fonction d'application partagée ; `apply_default_style(layer, raw)` : enveloppe illisible ou refusée → rien, sans erreur.
- [x] `analysis.py`, `vector_output.py` -- appliquer `layer_style` après la pose.
- [x] tests : un par type de la matrice (noyau), champ caché transmis et jamais journalisé (session, rejeu), extension (appliqué, ignoré si absent ou refusé, champs de `result-fields.json` = constantes d'`analysis.py`).
- [x] `qgis-plugin/tests/probe_layer_names.py` -- étendre (styles posés par les vrais gestes, pente et champ de vision par `layer.set_style` du style de résultat) ; rendu PNG de la carte regardé.
- [x] `docs/canal-local.md` -- champ réservé `layer_style`.

**Acceptance Criteria:**
- Given un projet sous QGIS réel, when pente, champ de vision, sélection, décompte, tampon sont posés, then chacun a un style lisible et la carte reste visible dessous ; `layer.set_style` ensuite l'emporte.
- Given `probe_pdf_charge.py`, when il est rendu en PNG, then il est regardé et toutes les sondes PDF restent OK.

## Implementation Notes

- Noyau : `core/src/style/layer.rs` (`default_style`, `kind_of`, couleurs ColorBrewer sourcées, champs de mesure en constantes gardées égales à `fixtures/result-fields.json`) ; `LAYER_STYLE_FIELD` dans `registry.rs` ; `Router::call_with_layer_name` devient `Router::call_placing(id, params, PlacedLayer { name, style })` ; `journal::layer_name_of` devient `placed_layer_of`, même chemin (`compose_inputs`) en session et au rejeu : une ouverture `out:k.n` est stylée d'après la commande de l'étape `k`, un raster ouvert n'a pas de style par défaut. La session refuse `layer_style` donné par l'appelant comme `layer_name`.
- Valeurs choisies : sélection `single` contour #bd0026 seul, 0,8 mm, sans remplissage (revue) ; zone `single` #08519c / #9ecae1, 0,6 mm, opacité 0,5 ; ligne #54278f 0,8 mm ; points #fd8d3c cerclés de #000000 ; mesure `graduated` (`SUMWEIGHT` avec `weight_field`) Jenks 5 classes #ffffcc → #800026, contour #737373 0,1 mm, enveloppe `opacity` 0,7 (`RESULT_OPACITY`). `analysis.area` sans unité connue : aucun style. `layer.open_raster` n'a jamais de style par défaut (condition explicite). Contrat d'enveloppe : `fixtures/default-styles.json`, vérifié des deux côtés et lu par la sonde.
- Extension : `style_gestures.apply_style` (extrait de `SetStyleGesture._open`), `normalize_default_style`, `apply_default_style(layer, raw, backend=None)` (toute erreur avalée, rend False) ; `QgisBackend.set_layer_opacity` posé après le rendu. `analysis.py` (`_load`) et `vector_output.py` (`_open`) passent le champ à `backend.apply_default_style` seulement s'il est présent.
- Sonde `probe_layer_names.py` étendue, lancée sous QGIS 3.44.15 : `RÉSULTAT : OK`, `carte.png` et `carte-apres-set-style.png` regardés (sélection, voile bleu, dégradé à 70 %, pente et champ de vision lisibles ; `layer.set_style` l'emporte). `probe_pdf_charge.py` : `RÉSULTAT : OK`, PNG A3 regardée.

- Vérification finale (2026-12-03) : `probe_layer_names.py` `RÉSULTAT : OK`, `carte.png` regardé (routes sélectionnées en traits rouge sombre, zones en voile bleu, décompte en dégradé à 70 %, pente et champ de vision en rampe de résultat, points hauts orange, carte visible dessous ; `layer.set_style` ensuite l'emporte) ; `probe_pdf_charge.py` `RÉSULTAT : OK`, `a3-paysage.png` regardé.

## Plan Change Log

## Review Triage Log

Passe 1 (thorough : quick, edge-case-hunter, verification-gap) — high 0, medium 4, low 8, false 1, maybe-false 0 ; rejetés : 4.

| # | Lentille | Constat | Verdict | Route | Preuve / action |
|---|---|---|---|---|---|
| 1 | edge | une sélection de polygones remplie d'orange à 0,8 masque la carte | medium | patch | sélection en contour seul #bd0026, 0,8 mm, sans remplissage (« contour épais, couleur vive » du ticket) |
| 2 | vgap | l'enveloppe `{style, opacity}` n'est partagée par aucun test : une dérive ferait tomber tous les styles en silence | medium | patch | `fixtures/default-styles.json` lu des deux côtés (le noyau compose exactement, l'extension accepte et applique) |
| 3 | vgap | le vrai chemin `layer.open_vector` + style n'est essayé nulle part sous QGIS | medium | patch | étape de points hauts ajoutée à la sonde, rendu vérifié |
| 4 | quick, vgap | la sonde dit ses enveloppes gardées égales par les tests du noyau : faux | medium | patch | enveloppes lues dans `default-styles.json` ; docstring dit que pente et champ de vision restent recopiés |
| 5 | edge | décompte pondéré gradué sur `NUMPOINTS` au lieu de `SUMWEIGHT` | low | patch | `SUMWEIGHT` si `weight_field`, fixture et tests des deux côtés |
| 6 | edge | `expect` sur la rampe de la table : panique possible | low | patch | `?`, aucun style plutôt qu'une panique |
| 7 | quick | exclusion des rasters ouverts vraie par hasard | low | patch | condition explicite sur `layer.open_raster`, test avec `terrain.peaks` ouvert en raster |
| 8 | quick | échecs du style par défaut avalés sans trace | low | patch | message au journal de QGIS (« Cassini », avertissement), l'étape réussit toujours |
| 9 | quick | sonde : une étape ratée finit en trace Python, sans `RÉSULTAT` | low | patch | `layer_of()` et `report()` : toujours une ligne `RÉSULTAT` |
| 10 | quick | `NOTICE` ne cite que les couleurs extrêmes de `table.rs` | low | patch | étendu aux classes intérieures |
| 11 | quick | trois lignes vides (E303), `format!` sans argument | low | patch | corrigés |
| 12 | edge | opacité appliquée deux fois (symbole et couche) : 0,25 / 0,64 | false | reject | l'enveloppe d'un style `single` ne porte pas d'opacité ; `_plain_vector` remet la couche à 1, seule celle du symbole compte |
| 13 | edge | `dissolve`/`difference` sur lignes ou points reçoivent le voile | low | reject | trait #08519c à 0,5 reste lisible ; la géométrie de sortie n'est pas connue du noyau sans lecture |
| 14 | edge | exception après `setRenderer` : couche à moitié stylée | low | reject | les contrôles qui refusent passent avant tout changement ; reste un défaut de QGIS, journalisé |
| 15 | edge | `serve/tests.rs` lie présence du nom et du style | low | reject | vrai pour le plan de démo tel qu'il est ; un test, pas un défaut |

## Design Notes

Décisions (2026-12-03, prises par l'agent, accord du propriétaire « oui lance les deux tickets ») :
- Decision: champ caché `layer_style`, comme `layer_name` (bogue 12), plutôt qu'une ligne `layer.set_style` dictée : une ligne de plus décalerait les numéros d'étape, donc les noms de fichiers des étapes suivantes et le journal ; et un dégradé que QGIS ne sait pas classer ferait échouer l'étape, alors qu'un style par défaut ne doit jamais la faire échouer.
- Decision: la forme `StyleSpec` ne change pas (catalogue figé, CLAUDE.md §6) ; `graduated` n'a pas d'opacité : l'enveloppe du champ caché porte l'opacité de la couche (0,7, celle des rasters de résultat, `RESULT_OPACITY`).
- Decision: les noms des champs de mesure sont ceux qu'écrit l'extension (`NUMPOINTS`, `length_m`, `_mean`, `area_m2`/`area_ha`) ; le noyau les connaît comme constantes, gardées égales par un fichier partagé lu des deux côtés, comme `fixtures/style-cases.json`.
- Decision: les rasters de résultat gardent leur style dicté et journalisé (bogue du fond noir) ; la sonde vérifie qu'il s'applique sous QGIS réel.

## Verification

**Commands:**
- `CARGO_TARGET_DIR=~/ct-linux cargo test -p cassini-core` -- vert
- `CARGO_TARGET_DIR=~/ct-linux cargo clippy -p cassini-core --all-targets -- -D warnings` ; `cargo fmt --check` -- propre
- `python3 -m unittest discover -s qgis-plugin/tests` ; `python3 qgis-plugin/tests/check_extension.py` -- vert

**Manual checks (if no CLI):**
- Sous QGIS 3.44.15 (`QT_QPA_PLATFORM=windows`) : sonde des couches créées, rendu de la carte en PNG regardé ; `probe_pdf_charge.py` rendu et regardé, `RÉSULTAT : OK`.

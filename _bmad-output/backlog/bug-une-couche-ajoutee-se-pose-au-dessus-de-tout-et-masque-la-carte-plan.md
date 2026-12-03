---
title: 'Une couche de polygones ajoutée se range avec les surfaces et laisse voir la carte'
type: 'bugfix'
ticket: '3'
created: '2026-12-03'
status: 'built'
baseline_revision: '4801b20628859d7961abb006c63e1a7a635665a2'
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

**Problem:** `layer.add` d'un fichier de polygones pose la couche en tête de l'arbre du projet avec le symbole par défaut de QGIS (remplissage plein, couleur au hasard) : sur le PDF qui suit, un aplat opaque cache l'image, les routes, les points et leurs étiquettes.

**Approach:** Dans le geste `layer.add` seul (extension), une couche vecteur de polygones est insérée juste au-dessus de la première couche dessinée qui n'est ni de points, ni de lignes, ni sans géométrie (donc au-dessus des rasters et des autres surfaces, sous les lignes et les points), dans le groupe de cette couche ; et, si le fichier n'apporte pas son propre style, son remplissage devient transparent (même teinte à 25 % d'opacité) avec un contour opaque de la même teinte.

Decision (2026-12-03) : correctif dans l'extension, sans paramètre nouveau. AD-5 interdit à l'extension logique métier, calcul géographique et nommage ; le rang d'insertion et le rendu initial d'une couche ouverte sont un défaut d'affichage, comme le symbole au hasard que QGIS pose déjà, que le noyau peut toujours remplacer (`layer.set_style`, `layer.arrange`, qui s'appliquent ensuite sans changement). Un paramètre dicté par le noyau toucherait le catalogue figé et le noyau Rust, que ce poste ne sait pas construire.

Decision (2026-12-03) : le résultat de `layer.add` ne change pas (mêmes champs, mêmes valeurs) : un journal d'avant se rejoue à l'identique (AD-11) ; seule la carte rejouée est mieux rangée.

Decision (2026-12-03) : un style propre au fichier (style par défaut d'un GeoPackage, `.qml` à côté) est gardé tel quel ; seul le symbole par défaut de QGIS est éclairci. Les couches de points, de lignes, les tableaux et les rasters gardent le comportement d'avant (en tête, style par défaut) ; le raster ajouté par-dessus tout est noté au deferred-work.

## Boundaries & Constraints

**Always:** fichier d'origine jamais modifié ; accès à Qt par `qgis.PyQt`, `qgis.core` seulement dans `QgisBackend` ; règles pures (rang, couleurs) testables sans QGIS ; commentaires et docstrings en français.

**Never:** changer le schéma, le résultat ou les erreurs de `layer.add`, le catalogue, le noyau ; toucher une couche déjà au projet ; ajouter une dépendance.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Reproduction | points, routes, image ; ajout de `limites.gpkg` | couche sous les routes, au-dessus de l'image ; remplissage à 25 %, contour opaque | No error expected |
| Autre surface présente | points, polygones A, image | nouvelle couche juste au-dessus de A | No error expected |
| Projet sans surface | points et lignes seulement | nouvelle couche en bas de la racine | No error expected |
| Projet vide | aucune couche | seule couche | No error expected |
| Surface dans un groupe | groupe contenant lignes puis image | inséré dans ce groupe, au-dessus de l'image | No error expected |
| Style propre au fichier | GeoPackage avec style par défaut | style du fichier gardé ; rang appliqué | No error expected |
| Points, lignes, tableau, raster | — | comme avant : en tête, style par défaut | No error expected |

</frozen-after-approval>

## Code Map

- `qgis-plugin/cassini_qgis/layer_add.py` -- `QgisBackend.add` (l. 116) pose la couche par `addMapLayer(layer)` (en tête). `_open` (l. 157-201) appelle `backend.add(layer)` pour tout vecteur. Ajouter les fonctions pures `surface_slot(kinds)` (index d'insertion dans la liste des couches dessinées de haut en bas, genres `point`/`line`/`none`/`polygon`/`raster`/`other`) et `soft_fill(rgba)` → `(fill_rgba, stroke_rgba)` ; dans `QgisBackend` : `is_polygon(layer)`, `add_surface(layer)` (`addMapLayer(layer, False)` puis `insertLayer` dans le parent du nœud trouvé par `surface_slot` sur `layerTreeRoot().findLayers()`, sinon en bas de la racine), `soften(layer)` (si `loadDefaultStyle()` rend faux et que le rendu est un `QgsSingleSymbolRenderer` : couleurs de `soft_fill`, contour 0,5 mm). `loadDefaultStyle()` vérifié sous QGIS 3.44.15 : `('', False)` sans effet quand le fichier n'a pas de style, `True` quand le GeoPackage en porte un.
- `qgis-plugin/tests/test_layer_add.py` -- `FakeBackend` (l. 22) : ajouter `is_polygon`, `add_surface`, `soften` ; tests à côté des existants.
- `qgis-plugin/tests/probe_legend_loaded.py` -- modèle de sonde (projet en mémoire, espion sur `exportToPdf`, PNG).
- `qgis-plugin/cassini_qgis/layout_export.py` -- geste `layout.export_pdf` utilisé tel quel par la sonde ; non touché.
- `qgis-plugin/cassini_qgis/inventory.py` l. 78 -- l'inventaire suit l'ordre de l'arbre : la couche ajoutée y apparaît plus bas ; aucun changement.

## Tasks & Acceptance

**Execution:**
- [x] `qgis-plugin/cassini_qgis/layer_add.py` -- `surface_slot`, `soft_fill`, méthodes du fond, branchement dans `_open` pour un vecteur de polygones ouvert par `path` ; docstring du module -- corrige le défaut.
- [x] `qgis-plugin/tests/test_layer_add.py` -- `surface_slot` sur les cas de la matrice ; `soft_fill` (même teinte, alpha 64, contour opaque) ; un polygone passe par `add_surface` et `soften`, une ligne et un tableau par `add` seul, résultat inchangé.
- [x] `qgis-plugin/tests/probe_layer_add_surface.py` -- sonde sous QGIS réel : MNT de test, routes, points étiquetés ; `limites.gpkg` couvrant l'emprise écrit en temporaire ; ajout par le geste réel, puis export par le geste `layout.export_pdf` ; relève l'ordre et l'alpha ; second cas : GeoPackage portant son style, gardé ; PDF et PNG écrits.
- [x] `qgis-plugin/README.md` -- si un essai manuel décrit l'ajout d'une couche, dire le rang et le remplissage.

**Acceptance Criteria:**
- Given la sonde sous QGIS 3.44.15, when elle ajoute `limites.gpkg` puis exporte, then l'arbre est points, routes, limites, MNT, le remplissage est à alpha 64 et le contour opaque ; le cas stylé garde sa couleur.
- Given le PDF rendu en PNG, when on le regarde, then le MNT, les routes, les points et leurs étiquettes se voient à travers les limites.

## Implementation Notes

- Implémenté directement, sans sous-agent de codage : les règles du dépôt, le catalogue et les AD sont déjà chargés dans cette session, et la vérification passe par le vrai QGIS sous Windows, conduit d'ici.
- `layer_add.py` : `surface_slot`, `soft_fill` (alpha 64, contour opaque de même teinte), `QgisBackend.is_polygon`, `_kind`, `add_surface` (`addMapLayer(layer, False)` puis `insertLayer` dans le parent de la couche trouvée, rang retrouvé par `layerId`), `soften` (`loadDefaultStyle()` d'abord ; contour 0,5 mm en `Qgis.RenderUnit.Millimeters`). `_open` : un vecteur de polygones ouvert par `path` passe par `soften` puis `add_surface` ; un tableau jamais.
- Tests : `test_surface_slot` (cas de la matrice), `test_soft_fill_keeps_the_hue_and_lets_the_map_show`, `test_a_polygon_layer_is_placed_with_the_surfaces_and_softened` (échoue avant : rien ne passe par `add_surface`), `test_points_lines_and_tables_keep_the_top_and_their_style`. 1219 tests verts ; garde de l'extension propre.
- Sonde `probe_layer_add_surface.py`, quatre cas (reproduction, groupe, sans surface, style du fichier) : OK sous QGIS 3.44.15. Sur le code d'avant : ÉCHEC aux quatre (limites en tête, remplissage `#c43c39` alpha 255) ; son PDF rendu en PNG montre un aplat rouge plein, seules les étiquettes 1, 2, 3 restent. Après : PNG regardé, MNT, routes orange, points et leurs étiquettes visibles à travers un voile vert clair, contour vert ; légende points, routes, limites, MNT.
- Après relecture : `_kind` prend le nœud (décoché ou sans couche = `none`) ; `soften` ne retouche qu'un remplissage simple seul, sinon opacité du symbole ; sonde à six cas, OK sous QGIS 3.44.15 ; PNG du PDF regardé de nouveau : carte, routes, points et étiquettes visibles sous un voile rose clair (teinte au hasard), contour opaque. Unitaires verts, garde propre, aucun `.aux.xml` dans `fixtures/`.
- `qgis-plugin/README.md` : point 5 de la recette de `layer.add`. Raster ajouté par-dessus tout : deferred-work.

## Plan Change Log

## Review Triage Log

**Passe 1 (2026-12-03, lentille `quick`)** — high 0, medium 2, low 4, false 0, maybe-false 0 ; un rejeté.

| # | Constat | Verdict | Route | Preuve / action |
|---|---------|---------|-------|-----------------|
| 1 | `soften` : `hasattr(setStrokeColor)` toujours vrai ; un symbole par défaut en dégradé (style du projet) n'a pas `setStrokeWidth` : `AttributeError`, `layer.add` échoue | medium | patch | Vérifié : `setStrokeColor` est sur `QgsSymbolLayer`. Retouche seulement d'un `QgsSimpleFillSymbolLayer` seul, sinon `symbol.setOpacity(64/255)` ; cas 6 de la sonde (dégradé réglé dans le style du projet) : ajout réussi, opacité 0,25. |
| 2 | `soften` : seule la première couche de symbole est éclaircie | low | patch (même correction que 1) | Un symbole à plusieurs couches passe entier à l'opacité 0,25. |
| 3 | `add_surface` : une couche décochée (ou un nœud sans couche) compte comme surface ; une surface cachée au-dessus des routes y ferait monter les limites | medium | patch | Vérifié (`findLayers()` rend les nœuds décochés). `_kind(node)` rend `none` pour un nœud décoché ou sans couche ; cas 5 de la sonde OK. |
| 4 | `add_surface` : échec après `addMapLayer(layer, False)` laisse une couche sans nœud | low | rejeté | `next(...)` trouve toujours le nœud tiré de `findLayers()` du même arbre ; garde de plus pour un cas non atteint. |
| 5 | Les méthodes réelles du fond ne sont testées que par la sonde ; `assertLessEqual` redondant | low | patch | Règle du dépôt : `qgis.core` seulement dans `QgisBackend`, couvert par la sonde (six cas) ; assertion redondante retirée. |
| 6 | README, point 5 : oublie les tableaux et les autres genres | low | patch | Phrase complétée (couche cochée, ni tableau, maillage…). |

## Verification

**Commands:**
- `python3 -m unittest discover -s qgis-plugin/tests` -- expected: tout vert
- `python3 qgis-plugin/tests/check_extension.py` -- expected: OK
- `python-qgis-ltr.bat qgis-plugin\tests\probe_layer_add_surface.py` (QGIS 3.44.15, `QT_QPA_PLATFORM=windows`) -- expected: `RÉSULTAT : OK`

**Manual checks (if no CLI):**
- PNG du PDF (`gdal_translate --config GDAL_PDF_DPI 60`) : carte visible sous les limites.

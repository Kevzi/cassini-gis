---
title: "Un résultat d'analyse en polygones se range avec les surfaces et laisse voir la carte"
type: 'bugfix'
ticket: '7'
created: '2026-12-03'
status: 'built'
baseline_revision: '5d240b7655dfa5cf5e92db9d1759c4c2da950a02'
route: 'oneshot'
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

**Problem:** Une couche de polygones produite par une analyse (geste `ProcessingGesture`, par exemple `analysis.count_points_in_polygon`) ou par une commande du noyau ouverte par `layer.open_vector` entre en tête de l'arbre du projet avec le symbole par défaut de QGIS, plein : le PDF d'un plan suivant, qui ne la met pas en évidence (`focus` ne vaut que pour le plan de l'export), n'est qu'un aplat qui cache l'image, les routes et les points.

**Approach:** Réutiliser la règle du bogue 3 (`layer_add.py`) : une fonction `place_vector(backend, layer)` y porte « polygones → `soften` puis `add_surface`, sinon `add` », appelée par `layer.add` (sans changement de comportement), par `analysis.QgisBackend.load_output` et par `vector_output.QgisBackend.add_vector` à travers le fond de `layer_add`. Une sortie de polygones se pose donc juste au-dessus de la première surface ou du premier raster dessiné, sous les lignes et les points, remplissage à 25 % et contour opaque.

Decision (2026-12-03) : correctif dans l'extension, sans paramètre nouveau, comme au bogue 3 (AD-5 : rang et rendu initial d'une couche ouverte sont un défaut d'affichage que le noyau remplace par `layer.set_style` / `layer.arrange`). Catalogue et noyau Rust non touchés.

Decision (2026-12-03) : les résultats des gestes (`layer_id`, `name`, `feature_count`, `crs`, résumés) ne changent pas : un journal d'avant se rejoue sans divergence (AD-11) ; seule la carte rejouée est mieux rangée. Dans le plan de l'export, `focus` remet toujours les résultats en tête de la mise en page (entrée 7.9), inchangé.

Decision (2026-12-03) : `surface_slot` (bogue 3) passe une surface posée au-dessus d'une couche dessinée de points ou de lignes ; un raster en tête reste une référence (sinon la nouvelle surface passerait dessous, invisible). Avant, une surface posée au-dessus des points (projet d'avant le correctif, couverture de sites ouverte en tête, choix de l'utilisateur) faisait monter la nouvelle avec elle, au-dessus des points : c'est le cas de la sonde du projet chargé. Une couche déjà au projet n'est jamais déplacée.

Decision (2026-12-03) : les sorties de points, de lignes, les rasters et les tableaux gardent le comportement d'avant (en tête, style par défaut).

</frozen-after-approval>

## Implementation Notes

Route `oneshot` : une vingtaine de lignes de code dans trois fichiers de l'extension, un test unitaire de la règle partagée, un contrôle ajouté à la sonde du projet chargé.

- `layer_add.py` : `place_vector(backend, layer)` (règle du bogue 3 partagée), appelée par `_open`, `analysis.QgisBackend.load_output` et `vector_output.QgisBackend.add_vector` (un tableau sans géométrie reste en tête) ; `surface_slot` passe les surfaces posées au-dessus de points ou de lignes.
- Surprise : la première sonde après correctif échouait encore, la couche `sites` (polygones, ouverte en tête) servant de référence à `surface_slot` ; d'où la troisième décision.
- `probe_pdf_charge.py` : décompte des villages par le vrai geste `analysis.count_points_in_polygon` et GeoJSON du noyau par le vrai geste `layer.open_vector`, contrôles [bogue 7] (rang sous points et lignes, alpha < 200). Code d'avant (`git checkout 5d240b7` des trois modules) : quatre ÉCHEC [bogue 7] (au-dessus de ponts…rivières, alpha 255) ; le PNG A3 montrait un aplat rouge plein, seules les étiquettes restaient. Après : OK, PNG A3 regardé — image, routes, points et étiquettes visibles à travers deux voiles gris clair ; les sorties 100-102 d'un projet d'avant restent en tête et opaques (jamais déplacées).
- 1229 tests unitaires verts, garde propre, `probe_layer_add_surface.py` OK (six cas), aucun `.aux.xml` dans `fixtures/`. README de l'extension, point 5, mis à jour.

## Review Triage Log

**Passe 1 (2026-12-03, lentille `quick`)** — high 0, medium 1, low 4, false 0, maybe-false 0.

| # | Constat | Verdict | Route | Preuve / action |
|---|---------|---------|-------|-----------------|
| 1 | `surface_slot` : un raster en tête (posé après les points) fait passer la nouvelle surface dessous, invisible | medium | patch | Vérifié (`["raster","point","line"]` rendait 3). Seules les surfaces au-dessus de points ou de lignes sont passées ; tests ajoutés (`raster` en tête → 0). |
| 2 | README, point 5, décrit l'ancienne règle et ignore les sorties d'analyse | low | patch | Point 5 réécrit. |
| 3 | Sonde : ouverture des sorties 100-102 dans un `assert` | low | patch | Revenu à `open_vector` (sorties opaques en tête d'un projet d'avant, voir 5). |
| 4 | Sonde : le contrôle [bogue 7] peut disparaître sans échec | low | patch | `check(7, …)` en échec si les limites manquent ou si la couche produite est introuvable. |
| 5 | Sonde : le scénario « sorties opaques en tête » perdu | low | patch | Rétabli ; c'est le cas que la troisième décision vise. |
| 6 | `vector_output.add_vector` sans aucune vérification | low | patch | Sonde : GeoJSON du noyau ouvert par le vrai geste `layer.open_vector`, deux contrôles [bogue 7]. |

## Verification

**Commands:**
- `python3 -m unittest discover -s qgis-plugin/tests` -- expected: tout vert
- `python3 -I qgis-plugin/tests/check_extension.py` -- expected: OK
- `python-qgis-ltr.bat qgis-plugin\tests\probe_pdf_charge.py` (QGIS 3.44.15, `QT_QPA_PLATFORM=windows`) -- expected: `RÉSULTAT : OK`, contrôle [bogue 7] en échec sur le code d'avant

**Manual checks (if no CLI):**
- PNG de l'A3 paysage (60 dpi) : image, routes, points et étiquettes visibles à travers le résultat du décompte.

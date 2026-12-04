---
title: "Un raster ajouté se range avec les rasters ; les sorties opaques d'un ancien projet sont éclaircies sur la page du PDF"
type: 'bugfix'
ticket: '23'
created: '2026-12-04'
status: 'built'
baseline_revision: 'a6a1626eece3f923f5bf8230f2a21e9931d2358c'
route: 'full'
route_source: 'auto'
risk: 'high'
review: 'thorough'
review_source: 'auto'
lenses_ran: ['blind-hunter', 'edge-case-hunter', 'verification-gap', 'intent-alignment']
review_loop_iteration: 0
context: []
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Un GeoTIFF ouvert par `layer.add` se pose en tête de l'arbre et cache les vecteurs ; dans un projet d'avant les bogues 3 et 7, les sorties de polygones de Cassini au symbole plein, en tête, font du PDF un aplat.

**Approach:** `layer.add` (raster) insère la couche juste au-dessus du premier raster dessiné de l'arbre, dans son groupe, ou en bas de la racine s'il n'y en a pas. À l'export PDF, une sortie de polygones de Cassini (nom selon `OUTPUT_NAME`) au symbole simple plein, non mise en évidence par `focus`, posée au-dessus d'une couche dessinée de points ou de lignes, est remplacée sur la page par un clone éclairci (règle `soft_fill` du bogue 3) rangé juste sous la plus basse de ces couches de points ou de lignes ; le projet n'est pas touché.

## Boundaries & Constraints

**Always:** clones jamais ajoutés au projet, tenus jusqu'à l'export comme `focus_clones` ; accès à `qgis.core` par les seuls fonds ; règles de décision en fonctions pures testables sans QGIS. Résultats des gestes inchangés.

**Never:** déplacer ou restyler une couche du projet à l'export ; toucher au noyau ou au catalogue ; changer le rendu d'un raster ajouté ; traiter une couche qui n'est pas une sortie de Cassini.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Raster sous vecteurs | arbre : points, lignes, polygone, raster | nouveau raster juste au-dessus du raster existant | aucune |
| Aucun raster | arbre : points, polygone | nouveau raster en bas de la racine | aucune |
| Raster décoché | seul raster de l'arbre décoché | compte comme absent : en bas | aucune |
| Sortie opaque d'avant | `100-analysis.count_points_in_polygon` plein au-dessus des points | clone à 25 % sous les points sur la page ; projet inchangé | aucune |
| Sortie déjà éclaircie | remplissage alpha < 255 | inchangée | aucune |
| Sortie stylée (dégradé, catégories) | rendu autre qu'un symbole simple | inchangée | aucune |
| Résultat du plan (`focus`) | sortie du plan de l'export | règle 7.9 inchangée | aucune |
| Couche de l'utilisateur pleine | `parcelles` plein au-dessus des points | inchangée | aucune |

</frozen-after-approval>

## Code Map

- `qgis-plugin/cassini_qgis/layer_add.py` -- `surface_slot(kinds)` (l. 61) modèle d'une règle pure sur les genres de l'arbre ; ajouter `raster_slot(kinds)` (index du premier `raster`, sinon `len(kinds)`) et `QgisBackend.add_raster(layer)` calqué sur `add_surface` (l. ~200, `_kind` compte un nœud décoché comme `none`). `_open_raster` (l. ~343) appelle `backend.add(layer)` : passer à `add_raster`. `soft_fill` (l. ~78) et `SOFT_FILL_ALPHA` à réutiliser.
- `qgis-plugin/tests/test_layer_add.py` (ou le fichier de tests de `layer_add` : chercher `class FakeBackend`) -- faux fond : ajouter `add_raster` ; tests de `raster_slot` et du geste raster.
- `qgis-plugin/cassini_qgis/layout_export.py` -- carte vers l. 1034-1058 : `drawn` (liste des couches dessinées, de haut en bas), `focus`, `highlighted_clone` (l. 578) et `rounded_ramp_clone` (l. 671) comme modèles de clone, `focus_clones` tient les clones. `OUTPUT_NAME` / `output_step` (l. 544) reconnaît une sortie de Cassini par le nom de la couche. Ajouter une règle pure (sur genres, noms, « plein ou non ») qui rend le nouvel ordre et les couches à éclaircir, et un clone éclairci (`layer.clone()` puis la retouche de `soften`, sans `loadDefaultStyle`).
- `qgis-plugin/tests/test_layout_export.py` -- tests de la règle pure, matrice ci-dessus.
- `qgis-plugin/tests/probe_pdf_charge.py` -- elle ouvre déjà des sorties 100-102 opaques en tête (scénario « projet d'avant ») : ajouter un contrôle (clone éclairci sous les points sur la carte de la mise en page, couche du projet inchangée) et l'ouverture d'un GeoTIFF par le vrai geste `layer.add` (rang au-dessus du premier raster). Lancement : en-tête du fichier ; `QT_QPA_PLATFORM=windows` ; PNG du PDF à 60 dpi par `gdal_translate` (règle de CLAUDE.md §8).

## Tasks & Acceptance

**Execution:**
- [x] `layer_add.py` et ses tests -- `raster_slot`, `add_raster`, `_open_raster` -- critère 1.
- [x] `layout_export.py` et ses tests -- règle pure et clone éclairci des sorties opaques d'avant -- critères 2 et 3.
- [x] `probe_pdf_charge.py` -- contrôles ajoutés ; sonde jouée sous QGIS 3.44.15, PNG regardé, résultat dans Implementation Notes -- critère 4.
- [x] `qgis-plugin/README.md` -- point qui décrit le rangement des couches ajoutées.

**Acceptance Criteria:**
- Given les tests sans QGIS de l'extension et sa garde, when ils tournent, then ils sont verts, et les tests neufs échouent sur la base.

## Implementation Notes

- `layer_add.py` : `raster_slot(kinds)` (premier `raster` sous le dernier vecteur dessiné, sinon
  `len(kinds)`, voir Plan Change Log) ; l'insertion de
  `add_surface` est factorisée en `QgisBackend._insert(layer, rule)`, partagée par `add_raster` ;
  `_open_raster` appelle `add_raster`. La retouche de `soften` est sortie en
  `QgisBackend.soften_symbol(layer)` (statique, sans `loadDefaultStyle`), reprise par le clone.
- `layout_export.py` : règle pure `soft_outputs(entries)` sur `(genre, nom, plein, focus)` qui rend
  `(ordre, éclaircies)` ; `drawn_kind`, `is_plain_fill` (symbole unique, une couche de remplissage
  simple uni, alpha 255, symbole et couche opaques) et `soft_clone` côté QGIS. Appliquée dans
  `compose` après les clones de `focus` et de rampe, sous `ramp_clones` (donc pas dans un atlas, qui
  ne retrouverait pas le clone) ; `layers` et `drawn` sont réordonnés ensemble, la légende suit
  l'ordre de la carte ; les clones vont dans `focus_clones`. Un clone qui échoue laisse la couche
  dessinée telle quelle, à sa place.
- Tests : `test_raster_slot`, `test_a_raster_is_placed_with_the_rasters_and_keeps_its_style`,
  `SoftOutputsTest` (3 tests, matrice) ; les 5 échouent sur `a6a1626` (vérifié sur une copie de la
  base), verts ici. Garde : propre ; 1 280 tests verts.
- Après relecture : règles 1 et 2 du Plan Change Log, test `test_an_output_never_goes_under_a_surface`
  ([sortie, points, polygone plein, lignes] et [sortie, points, raster, lignes]) ; la sonde
  contrôle l'alpha exact du clone (`SOFT_FILL_ALPHA`, 64) et ouvre `105-analysis.buffer`, sortie
  déjà éclaircie au-dessus des points, ni clonée ni déplacée sur la page (les sorties 100 à 102
  sont désormais ouvertes avant les sites, pour que leur descente passe les points). Rejouée :
  `RÉSULTAT : OK`, 78 contrôles, PNG A3 regardé (105 violette translucide au-dessus des points).
- Sonde `probe_pdf_charge.py` sous QGIS 3.44.15 (`QT_QPA_PLATFORM=windows`) : `RÉSULTAT : OK`,
  78 contrôles. Bogue 23 : GeoTIFF de secteur ouvert par `layer.add` au rang 23 sur 27, juste
  au-dessus de « ombrage », sous tous les vecteurs ; sur la carte de « a3-paysage », 102, 101, 100
  sont des clones à alpha 64 juste sous « rivieres » (plus basse couche de lignes), le décompte
  103 est la couche du projet ; après tous les exports, l'arbre garde son ordre et les trois
  sorties leur alpha 255. PNG à 60 dpi regardés (a3-paysage, a4-portrait) : image, MNT, routes,
  points et étiquettes visibles à travers les sorties d'avant, raster de secteur sous les
  vecteurs. `probe_layer_add_raster.py` et `probe_layer_add_surface.py` rejouées : OK.

## Plan Change Log

- 2026-12-04, après relecture : (1) `soft_outputs` — une sortie éclaircie ne descend plus « juste
  sous la plus basse couche de points ou de lignes », où une surface opaque de l'utilisateur ou un
  raster posé entre deux la cacherait : elle descend en passant points, lignes, tableaux et autres
  sorties qui descendent, et se pose au-dessus de la première surface (polygone qui reste, raster,
  autre genre), sinon en bas ; sans point ni ligne passé, elle reste à sa place, éclaircie.
  (2) `raster_slot` — la référence est le premier raster dessiné sous la dernière couche vecteur
  (points, lignes, polygones), sinon le bas : un raster en tête, au-dessus des vecteurs, ne fait
  plus poser le GeoTIFF en tête.

## Review Triage Log

Relecture `thorough`, 2026-12-04 (blind-hunter, edge-case-hunter, verification-gap, intent-alignment). Verdicts : 3 medium, 9 low ; intent-alignment : aligné.

- medium, patch — une sortie descendue « sous la plus basse couche de points ou de lignes » pouvait passer sous un polygone opaque ou un raster de l'utilisateur et disparaître de la carte : elle descend seulement jusqu'à la première surface, avec deux tests.
- medium, patch — un raster dessiné au-dessus des vecteurs (ombrage en tête) servait de repère, et le GeoTIFF repassait en tête : repère = premier raster dessiné sous le dernier vecteur dessiné.
- medium, defer — l'atlas garde l'aplat des anciennes sorties (l'algorithme d'atlas de QGIS ne retrouve pas un clone, comme pour les rampes arrondies).
- low, patch — l'opacité de 25 % n'était pas vérifiée par la sonde (seulement « < 255 ») : valeur exacte vérifiée.
- low, patch — `is_plain_fill` n'était exercé par rien : la sonde ajoute une sortie au nom de Cassini déjà stylée, ni clonée ni déplacée.
- low, defer — un fond en tuiles vectorielles, maillage ou nuage de points ne sert pas de repère au raster ajouté (il passe en bas, sous lui).
- low, defer — premier raster dans un groupe exclusif : QGIS décoche l'un des deux.
- low, defer — exclusion des résultats du plan (`focus`) dans `compose` non couverte par une sonde ; règle pure testée.
- low, defer — couleur définie par les données, mode de fusion ou effet ignorés par `is_plain_fill` ; échec du clone silencieux.
- low, defer — les rasters de terrain écrits par le noyau (`raster_output.py`) se posent encore en tête ; hors du ticket (`layer.add` seul).
- low, reject — la plus basse couche de points masquée par l'échelle compte quand même : effet cosmétique.
- low, reject — ordre personnalisé des couches de QGIS : la carte de mise en page suivait déjà l'ordre de l'arbre avant ce ticket.

## Verification

**Commands:**
- `python3 -I qgis-plugin/tests/check_extension.py` et `python3 -I -m unittest discover -s qgis-plugin/tests` -- expected : verts.
- `probe_pdf_charge.py` sous QGIS 3.44.15 -- expected : `RÉSULTAT : OK`.

**Manual checks (if no CLI):**
- PNG du PDF A3 de la sonde à 60 dpi : image, routes, points et étiquettes visibles à travers les sorties d'avant.

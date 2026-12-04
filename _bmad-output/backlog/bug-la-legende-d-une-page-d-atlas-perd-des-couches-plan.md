---
title: "Dans un atlas, le repli de la légende garde tous les symboles d'une couche, et une image en couleurs garde ses canaux nommés"
type: 'bugfix'
ticket: '24'
created: '2026-12-04'
status: 'built'
baseline_revision: '07a0a392c0603859776c141cc85cdf24827847f6'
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

**Problem:** Dans un atlas à légende repliée, chaque couche ne garde qu'un symbole choisi sur l'emprise de départ ; le filtre de la légende, recalculé par QGIS à chaque page, ôte la couche quand ce symbole n'y est pas dessiné, même si d'autres de ses classes le sont. Une image RVB, repliée sur son seul nom sans nœud, n'y figure jamais.

**Approach:** `collapse_legend` reçoit un mode atlas. Dans ce mode, il ne pose aucun ordre réduit à un symbole : chaque couche garde tous ses nœuds d'origine (hors intitulé de bande, bogue 15), et le texte et les colonnes réduits de l'essai restent ; une image RVB garde ses trois nœuds nommés « Rouge », « Vert », « Bleu » (`name_color_bands`). Le filtre de chaque page, remis par `mount_atlas`, ne garde que les nœuds qu'elle dessine. L'export simple garde le repli à un symbole d'aujourd'hui.

## Boundaries & Constraints

**Always:** la légende ne déborde jamais de sa colonne (garantie de `fit_legend` : cadre borné, légende coupée au pire) ; seuls les nœuds de la légende de la mise en page d'atlas changent ; accès à `qgis.core` dans les seules fonctions côté QGIS, règles en fonctions pures quand c'est possible.

**Never:** changer le rendu de l'export simple ; restyler une couche du projet ; toucher au noyau, au catalogue ou au résultat de `layout.export_atlas`.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Classe gardée absente | couche catégorisée, page sans la 1re classe, avec la 2e | la couche figure, par la 2e classe | aucune |
| Couche absente de la page | aucune entité dans le cadre | hors de la légende de la page (comme avant) | aucune |
| Image RVB sur la page | ortho RVB | « Rouge », « Vert », « Bleu » sous son nom | aucune |
| Export simple replié | même projet, sans atlas | légende identique à avant | aucune |
| Atlas sans repli | légende qui tient | identique à avant | aucune |

</frozen-after-approval>

## Code Map

- `qgis-plugin/cassini_qgis/layout_export.py` -- `collapse_legend(legend)` (l. ~423) : repli à un symbole ; RVB → `(node, None, False)` sans nœud. `fit_legend(layout, legend, ...)` (l. ~479) appelle le repli dans `measure`. `name_color_bands` (l. ~843) nomme les canaux (ne fait rien si un ordre est déjà posé). `mount_atlas` (l. ~1794) : construit la mise en page par le même chemin que l'export simple (chercher comment il appelle la composition et `fit_legend`), puis remet `setLegendFilterByMapEnabled(True)` sur la légende. Passer l'information « atlas » jusqu'au repli (paramètre, comme `ramp_clones`).
- `qgis-plugin/tests/test_layout_export.py` -- tests sans QGIS : la règle pure du choix des nœuds (à extraire si besoin) en mode atlas et simple.
- `qgis-plugin/tests/probe_atlas.py` -- sonde d'atlas sous QGIS 3.44 : ajouter un cas à légende repliée avec une couche catégorisée dont la 1re classe n'est que sur la 1re page, et une image RVB ; vérifier la légende de chaque page exportée (nœuds du modèle de la légende après `atlas.seekTo` / rendu de page, ou lecture du PDF) ; rendre les pages en PNG à 60 dpi (`gdal_translate`) et les regarder (CLAUDE.md §8).

## Tasks & Acceptance

**Execution:**
- [x] `layout_export.py` et ses tests -- mode atlas du repli -- critères 1 à 3.
- [x] `probe_atlas.py` -- cas à légende repliée, sonde jouée sous QGIS 3.44.15 (`QT_QPA_PLATFORM=windows`), PNG regardés, résultat dans Implementation Notes -- critère 4.
- [x] `probe_pdf_charge.py` rejouée -- export simple inchangé -- critère 3.
- [x] `qgis-plugin/README.md` -- point sur la légende de l'atlas.

**Acceptance Criteria:**
- Given les tests sans QGIS de l'extension et sa garde, when ils tournent, then ils sont verts, et les tests neufs échouent sur la base.

## Implementation Notes

- **Code** (`layout_export.py`) : règle pure `collapsed_node(kinds, kept, color_image, atlas)` extraite de
  `collapse_legend` ; elle rend `None` en mode atlas (la couche garde tous ses nœuds), sinon `(place,
  libellé)` comme avant. `collapse_legend(legend, atlas=False)` saute les couches à `None` et, en atlas,
  ne lève pas le filtre sur la carte. `atlas` est passé `mount_atlas` → `compose(atlas=True)` →
  `fit_legend(..., atlas)` → `collapse_legend`. L'export simple garde `atlas=False` partout : son chemin
  est inchangé (même choix de nœud, contrôlé par les tests et par les deux sondes). Les canaux nommés
  « Rouge », « Vert », « Bleu » viennent de `name_color_bands`, déjà appelé dans `compose` ; en atlas,
  rien ne les écrase. Le commentaire de `mount_atlas` est mis à jour (le renvoi au deferred-work ôté).
- **Tests sans QGIS** : `CollapsedNodeTest` (8 tests) — règle en mode simple (1re classe gardée, repli
  sur le 1er symbole, intitulé de bande sauté, couche sans symbole, image RVB sur son nom) et en mode
  atlas (couche catégorisée et image RVB entières), plus le passage du mode jusqu'au repli. Sur la base,
  le module ne s'importe pas (`collapsed_node` absent) : les tests échouent. Garde `check_extension.py`
  propre, 1 286 tests verts.
- **`probe_atlas.py`, cas 6** (QGIS 3.44.15, `QT_QPA_PLATFORM=windows`) : couche « arrêts » catégorisée
  (« Gare » sur la seule page Alpha, « Arrêt » sur les trois), « point isolé » sur Alpha seulement, une
  couche « remplissage » de 300 classes hors des pages (elle fait replier la légende), une ortho RVB
  sous les vecteurs. Constaté : export simple replié (essai (1.0, 1, True)), « arrêts » sur une ligne,
  ortho sur son seul nom ; atlas replié (essai (0.4, 3, True)), filtre posé, et page par page :
  Alpha = Gare + Arrêt, point isolé présent ; Bravo et Charlie = Arrêt, point isolé absent ; remplissage
  absent partout ; ortho = Rouge, Vert, Bleu sur les trois pages. `RÉSULTAT : OK`. Rejouée sur le code de
  la base : 6 échecs (« arrêts » réduit à son nom sur Alpha, absent de Bravo et Charlie ; ortho absente
  des trois pages) — la sonde attrape bien le bogue. PNG des trois pages et de l'export simple regardés :
  légendes conformes, carte et ortho visibles.
- **`probe_pdf_charge.py` rejouée** : `RÉSULTAT : OK`, PNG regardés ; l'export simple « a3-paysage » garde
  sa légende repliée d'avant (une ligne par couche, « ortho-2024 » sur son nom).
- **Colonne coupée, corrigée (demande du coordinateur)** : dans `fit_legend`, en atlas et sur les seuls
  essais repliés, les libellés passent à la ligne à la largeur d'une colonne
  (`setAutoWrapLinesAfter(atlas_wrap_width(largeur, colonnes, symbole))` = largeur / colonnes − symbole −
  `LEGEND_WRAP_MARGIN`, plancher `ATLAS_WRAP_MIN` = 5 mm), le mécanisme de `focus`. Le premier essai a
  suffi : pas besoin de choisir les colonnes autrement. Atlas non replié et export simple inchangés.
  Nouveau contrôle `legend_inside` dans les deux sondes, sur chaque page d'atlas après `seekTo`, filtre
  recalculé et `refresh` : cadre de l'élément dans la place de la légende, et contenu dessiné
  (`legend_content_size`) dans le cadre. Rejoué : `probe_atlas.py` et `probe_pdf_charge.py` `RÉSULTAT :
  OK` ; « Massif boisé » : contenu 54,2 × 42,3 mm dans un cadre de 59,3 × 173 mm ; PNG regardées, les
  trois colonnes entières (« mnt-25m », « ortho-2024 » visibles). Sans le retour à la ligne, le contrôle
  échoue sur « Massif boisé » (contenu de 86,2 mm pour un cadre de 72 mm). Test sans QGIS
  `test_a_folded_atlas_legend_wraps_its_labels_to_one_column`. Le texte reste à 40 % sur ce projet
  (essai (0.4, 3, True), mesuré sur le cadrage de départ) : lisible mais petit.
- **Relecture du coordinateur (mesure sur les pages, cadre fixe)** : en atlas, `compose(atlas=True)` ne
  fait plus tenir la légende ; `mount_atlas`, l'atlas posé, appelle `fit_atlas_legend`, qui joue
  `fit_legend(..., atlas=True, pages=...)` : chaque essai est mesuré sur les pages (`atlas.seekTo`,
  filtre recalculé), au plus 30 régulièrement espacées (`atlas_sample`, `ATLAS_MEASURED_PAGES`), la
  plus grande largeur et la plus grande hauteur retenues. Le cadre d'une légende d'atlas est toujours
  fixé à toute sa place (`setResizeToContents(False)`, 72 × 173 mm en A4 paysage). Le retour à la ligne
  à la largeur d'une colonne vaut pour tout essai d'atlas sur plusieurs colonnes ou replié (0 sur une
  colonne, texte entier). `compose` garde la place et la police (`legend_place`, `legend_family`) ;
  l'export simple appelle `fit_legend` comme avant. Plancher de `atlas_wrap_width` gardé et documenté
  dans son test. Les tests qui relisaient le source sont remplacés par `FitLegendTest` (`fit_legend` sur
  des doublures : mesure sur les pages, cadre fixe, retour à la ligne, export simple inchangé) et un test
  d'`atlas_sample` ; un seul relit encore le source (`mount_atlas` passe `atlas=True` à `compose`, non
  jouable sans QGIS). Ces tests ont attrapé une variable masquée (`sizes`) dans `measure`.
  Sondes rejouées sous QGIS 3.44.15 : `probe_pdf_charge.py` `RÉSULTAT : OK`, essai d'atlas **(0.85, 2,
  False)** au lieu de (0.4, 3, True), légende de chaque page dans son cadre (« Massif boisé » : 68,8 ×
  98,8 mm dans 72 × 173 mm) ; `probe_atlas.py` `RÉSULTAT : OK` : atlas replié (75 classes sur la seule
  page Alpha) essai (0.55, 3, True), tient ; atlas sans repli (ligne 5 de la matrice) essai (1.0, 1,
  False) ; une couche de 300 classes hors des pages, visible, ne fait replier aucun des deux mais fait
  replier l'export simple (essai (1.0, 1, True), une ligne par couche) ; légende dans son cadre sur
  chaque page des deux atlas. `probe_atlas_framing.py` `RÉSULTAT : OK`. PNG regardées : texte lisible,
  aucune colonne coupée, « mnt-25m » et « ortho-2024 » visibles.
- **Risque relevé, d'abord (corrigé ci-dessus)** : en atlas, la taille de la légende est mesurée sur le cadrage de
  départ, où toutes les classes du projet figurent. Sur un projet chargé (180 classes), l'essai retenu
  est le dernier, (0.4, 3, True), qui ne tient pas : texte à 40 % et cadre borné à 72 × 173 mm. Chaque
  page a peu de nœuds, mais trois colonnes larges (libellés longs : « Classe d'occupation du sol numéro
  03 ») débordent de la largeur : sur la page « Massif boisé » de `probe_pdf_charge`, la 3e colonne
  (« mnt-25m », « ortho-2024 ») est coupée hors du cadre et n'apparaît pas sur la PNG, alors que le
  modèle de la légende les contient (la sonde ne contrôle que le modèle, pas le rendu). C'est la
  garantie « coupée au pire » du plan, mais le texte minuscule et la colonne perdue sont visibles. Pistes
  hors de ce plan : mesurer la légende d'atlas page par page (la plus grande page), ou couper les longs
  libellés à la largeur d'une colonne (`setAutoWrapLinesAfter`) en atlas.
- Aucun `*.aux.xml` laissé dans `fixtures/` (les sondes écrivent dans `%TEMP%`).

## Plan Change Log

- 2026-12-04 — demande du coordinateur : en atlas replié, la 3e colonne de la légende sortait du cadre
  (page « Massif boisé » de `probe_pdf_charge`), régression de ce ticket. Ajouté dans ce ticket : retour
  à la ligne des libellés à la largeur d'une colonne (atlas replié seulement) et contrôle du rendu de la
  légende dans sa place, page par page, dans les deux sondes.
- 2026-12-04 — relecture du coordinateur : la légende d'atlas est mesurée sur ses pages (30 au plus), pas
  sur le cadrage de départ ; son cadre est toujours fixé à toute sa place ; retour à la ligne aussi sur
  les essais dépliés à plusieurs colonnes ; cas d'atlas sans repli ajouté à `probe_atlas.py` ; tests du
  source remplacés par des tests de comportement de `fit_legend`.

## Review Triage Log

Relecture `thorough`, 2026-12-04 (blind-hunter, edge-case-hunter, verification-gap, intent-alignment). Verdicts : 1 high, 3 medium, 8 low ; intent-alignment : aligné, le retour à la ligne ajouté est consigné au Plan Change Log.

- high, patch — l'atlas choisissait la taille de sa légende sur la carte de départ (toutes les classes du projet, même hors des pages) : texte à 40 % sur chaque page. La taille est choisie sur les pages elles-mêmes (30 au plus, réparties).
- medium, patch — une page plus zoomée (règles selon l'échelle) ou des colonnes rééquilibrées pouvaient faire grandir la légende sur les sources : cadre de l'atlas fixé à toute sa place, retour à la ligne aussi sur les essais à plusieurs colonnes non repliés.
- medium, defer — une page dont la légende ne tient même pas au plus petit essai est coupée sans avertissement (raster à classes nombreuses non filtré par QGIS) ; le résultat de l'atlas ne porte pas d'avertissement aujourd'hui.
- medium, patch — aucune vérification d'un atlas dont la légende tient sans repli (ligne 5 de la matrice) : cas ajouté à la sonde.
- low, patch — plancher de 5 mm d'`atlas_wrap_width` contraire au test ; tests par lecture du texte source remplacés quand c'est possible.
- low, defer — image en couleurs à bandes inhabituelles : l'atlas montre les intitulés de bande de QGIS.
- low, defer — une couche sans nœud de légende sort de l'atlas (préexistant).
- low, defer — vérifications par `seekTo` manuel et non par le PDF de `layout.export_atlas` ; « couche absente » lue sur l'arbre de la légende.
- low, reject — largeur réelle des symboles et mots sans espace : rattrapés par la mesure.

## Verification

**Commands:**
- `python3 -I qgis-plugin/tests/check_extension.py` et `python3 -I -m unittest discover -s qgis-plugin/tests` -- expected : verts.
- `probe_atlas.py` et `probe_pdf_charge.py` sous QGIS 3.44.15 -- expected : `RÉSULTAT : OK`.

**Manual checks (if no CLI):**
- PNG des pages d'atlas : la couche catégorisée et l'image RVB figurent à la légende des pages qui les dessinent.

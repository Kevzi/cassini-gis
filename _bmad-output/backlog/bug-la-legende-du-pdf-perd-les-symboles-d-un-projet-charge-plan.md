---
title: 'La légende du PDF garde un symbole par couche sur un projet chargé'
type: 'bugfix'
ticket: '1'
created: '2026-12-03'
status: 'built'
baseline_revision: 'c9f978161e2f5603486889f63d096b3a1bc0eb25'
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

**Problem:** Sur un projet d'une vingtaine de couches ou plus, la légende de `layout.export_pdf` se replie en noms seuls, sans aucun symbole ; elle cite aussi les tableaux sans géométrie et les sorties des plans précédents sous leur nom de fichier (« 100-analysis.dissolve »).

**Approach:** Dans l'extension seule (aucune logique métier, aucun changement du noyau), la légende repliée garde pour chaque couche une ligne « symbole + nom » ; les tableaux sans géométrie sont ôtés de la légende ; une couche encore nommée par le nom de fichier d'une sortie de Cassini est nommée « Résultat de l'étape N » dans la légende seule.

## Boundaries & Constraints

**Always:** la couche du projet garde son nom, son style, sa visibilité et sa place (seul le nœud de légende de la mise en page change) ; la légende ne déborde jamais de sa colonne (`fit_legend` garde sa garantie) ; un libellé posé par `focus` (entrée 7.9) ou par `layer.set_style` prime sur le nom de repli ; accès à Qt par `qgis.PyQt` seulement ; commentaires et docstrings en français.

**Never:** changer le noyau, le contrat de `layout.export_pdf` ou son résultat (`sources`, `layer_count` inchangés) ; ôter le tableau de la carte ou des sources ; renommer une couche que l'utilisateur a nommée lui-même ; ajouter une dépendance.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Projet chargé | 25 couches dont 6 catégorisées de 30 classes : la légende dépliée ne tient pas | légende repliée, une ligne par couche : un symbole présent dans le cadre + le nom de la couche | No error expected |
| Raster replié | MNT gris (intitulé de bande + rampe) | sa ligne garde la rampe (premier nœud qui n'est pas un simple libellé) | No error expected |
| Tableau | couche vecteur sans géométrie (CSV ouvert par `table`) | absente de la légende, dépliée ou repliée | No error expected |
| Sortie précédente | couche nommée `100-analysis.dissolve` ou `3-terrain.viewshed-visible` | nœud de légende « Résultat de l'étape 100 » / « … 3 » | No error expected |
| Nom d'utilisateur | couche « 2024-parcelles » ou « Zone tampon » | nom gardé tel quel | No error expected |
| Résultat de plan | sortie nommée par `focus` ou titrée par `layer.set_style` | libellé de `focus` / du style gardé | No error expected |

</frozen-after-approval>

## Code Map

- `qgis-plugin/cassini_qgis/layout_export.py` -- seul fichier de code à changer.
  - `collapse_legend` (l. 216) : aujourd'hui `setLegendNodeOrder(node, [])` → couche sans symbole. À remplacer par l'idiome déjà relevé sous 3.44 dans `apply_legend_labels` (l. 321-324) : ordre `[k]`, `setLegendNodeUserLabel(node, k, node.name())`, titre en `QgsLegendStyle.Style.Hidden` → une ligne symbole + nom. `k` = indice d'origine (`model.layerOriginalLegendNodes(node)`) du premier nœud que le filtre sur la carte a gardé (`model.layerLegendNodes(node)`) et qui n'est pas un `QgsSimpleLegendNode` ; sinon le premier nœud d'origine non simple ; aucun : ordre `[]` et titre visible comme avant. Le filtre sur la carte reste levé après le repli (déjà le cas).
  - `fit_legend` (l. 233) appelle `settle_legend_filter` avant `collapse_legend` : le filtre est donc calculé quand le repli lit les nœuds gardés.
  - `LayoutBackend.compose`, boucle de la légende (l. 742-755) : y sauter les vecteurs sans géométrie (`QgsVectorLayer` et `not layer.isSpatial()`), et après `apply_legend_labels` + libellé de `focus`, renommer le nœud quand `node.name()` est un nom de sortie de Cassini.
  - `apply_legend_labels` (l. 306), `hide_band_label` (l. 351) : à réutiliser, ne pas changer.
  - Docstring du module (l. 36-44, « Lisibilité ») : dire que la légende repliée garde un symbole par couche, sans tableau ni nom de fichier de sortie.
- Noms des sorties : `core/src/journal/history.rs::output_file` → `{step}-{id}{ext}` ou `{step}-{id}-{name}{ext}` ; les gestes d'ouverture nomment la couche du radical du fichier (`vector_output.py`, `analysis.py::load_output`). Les ids de commande sont `famille.verbe` en minuscules et `_`.
- Dans un plan, le noyau cache déjà les sorties précédentes (`core/src/focus.rs`, `merge_hidden`) ; hors plan ou dans un plan d'une seule étape, `focus` est absent : c'est le cas du bogue.
- `qgis-plugin/tests/test_layout_export.py` -- tests unitaires (doublures, sans QGIS) ; `LegendFitTest` (l. 667) teste `choose_legend_step`.
- `qgis-plugin/tests/probe_legend_loaded.py` -- **déjà écrite** pendant l'investigation : sonde sous QGIS réel qui reproduit le défaut (ÉCHEC sur `c9f9781` : 25 couches sans symbole, tableau présent, trois noms techniques) ; elle écrit PDF et PNG. Ne pas affaiblir ses contrôles.

## Tasks & Acceptance

**Execution:**
- [x] `qgis-plugin/cassini_qgis/layout_export.py` -- ajouter une fonction pure `output_step(name)` (rend l'entier N si `name` est un nom de sortie de Cassini `^(\d+)-[a-z][a-z0-9_]*\.[a-z0-9_]+(-[a-z0-9_]+)?$`, sinon None) et la constante `OUTPUT_LABEL = "Résultat de l'étape %d"` ; dans `compose`, sauter les tableaux et renommer le nœud (`setUseLayerName(False)`, `setName`, et `setLegendNodeUserLabel(node, 0, …)` quand la couche n'a qu'un nœud d'origine) -- légende lisible, couche du projet intacte.
- [x] `qgis-plugin/cassini_qgis/layout_export.py` -- réécrire `collapse_legend` comme décrit au Code Map ; mettre à jour la docstring du module et celles de `collapse_legend`, `fit_legend`, `LEGEND_STEPS` -- un symbole par couche repliée.
- [x] `qgis-plugin/tests/test_layout_export.py` -- tests unitaires de `output_step` : les lignes « Sortie précédente » et « Nom d'utilisateur » de la matrice (`100-analysis.dissolve` → 100, `3-terrain.viewshed-visible` → 3, `2024-parcelles`, `Zone tampon`, `100-analysis.dissolve copie`, `` → None).
- [x] `qgis-plugin/tests/probe_legend_loaded.py` -- la lancer sous QGIS 3.44.15 : RÉSULTAT OK ; relancer aussi `probe_layout_export.py` et `probe_layout_focus.py` (non-régression du repli et des libellés de `focus`).

**Acceptance Criteria:**
- Given un projet de 20 couches ou plus avec un tableau sans géométrie et des sorties de plans précédents, when on exporte un PDF, then chaque couche dessinée a au moins un symbole dans la légende, aucun tableau n'y figure et aucun nom de fichier de sortie n'y figure (sonde `probe_legend_loaded.py`, PDF rendu en PNG et regardé).
- Given la suite de l'extension, when elle tourne, then tous les tests passent, dont ceux de `output_step`.

## Implementation Notes

- 2026-12-03 : `output_step`, `OUTPUT_NAME`, `OUTPUT_LABEL` ajoutés avant `apply_legend_labels` ; dans `compose`, le tableau sans géométrie est sauté avant `install_legend`, et le renommage d'une sortie vient après le libellé de `focus` (il ne joue que si `node.name()` a encore la forme d'une sortie, donc un libellé de `focus` ou de `layer.set_style` prime). Le libellé du nœud 0 est aussi posé quand la couche porte `legend_nodes = none` (sinon l'ombrage garderait le nom technique).
- `collapse_legend` : les indices sont choisis pendant que le filtre sur la carte est encore actif (nœuds gardés comparés par identité aux nœuds d'origine), puis le filtre est levé. Écart relevé sur le rendu : une rampe de couleurs (`QgsColorRampLegendNode`) n'affiche que ses bornes, jamais un libellé ; le titre caché faisait donc disparaître le nom « mnt ». Pour une rampe, le titre reste visible au-dessus de la rampe (deux lignes au lieu d'une) ; les autres couches sont sur une ligne.
- Vérification : 1212 tests unitaires OK ; sous QGIS 3.44.15 hors écran, `probe_legend_loaded.py`, `probe_layout_export.py`, `probe_layout_focus.py` : RÉSULTAT OK. PNG de « projet-charge » regardée : 21 lignes symbole + nom, puis « mnt » au-dessus de sa rampe, aucun tableau (le texte du rendu hors écran est en pavés : les noms sont vérifiés par la sonde, pas à l'œil).

## Plan Change Log

- 2026-12-03 : rampe de couleurs repliée = titre visible + rampe (le Code Map prévoyait le titre caché ; la rampe n'écrit pas de libellé, le nom de la couche aurait disparu).

## Review Triage Log

Passe 1 (lentille `quick`, 2026-12-03) — high 0, medium 1, low 4, false 0, maybe-false 0.

| Verdict | Route | Constat | Preuve / action |
|---|---|---|---|
| low | patch | `collapse_legend` : un nœud image (`QgsImageLegendNode`, `QgsWmsLegendNode`) ne dessine pas de libellé, le nom de la couche disparaîtrait | Réel pour une couche locale à légende image (les couches distantes sont déjà hors de l'export). Corrigé : titre caché seulement pour `QgsSymbolLegendNode` / `QgsRasterSymbolLegendNode`. |
| medium | patch | Noms de la légende vérifiés par le code seul, pas à l'œil (rendu hors écran en pavés noirs) | Sonde relancée avec `QT_QPA_PLATFORM=windows` : le PDF rendu par `gdal_translate` montre « Résultat de l'étape 100/101/102 », 21 lignes symbole + nom, « mnt » au-dessus de sa rampe, aucun tableau. |
| low | patch | Docstring de la sonde : 25 couches annoncées, 23 construites | Corrigé (23). |
| low | patch | Trois lignes de docstring de 139 à 155 caractères | Rewrappées à ~100. |
| low | patch | Renommage d'une sortie : `setLegendNodeUserLabel(node, 0, …)` écraserait un `LEGEND_FIRST_LABEL` du style | Corrigé : appel sauté quand la couche porte `LEGEND_FIRST_LABEL`. |

Vérification après correctifs : `python3 -m unittest discover -s qgis-plugin/tests` OK (1212) ; `probe_legend_loaded.py`, `probe_layout_export.py`, `probe_layout_focus.py` : RÉSULTAT : OK sous QGIS 3.44.15.

## Design Notes

Décisions du 2026-12-03 (points ouverts tranchés par l'agent, le propriétaire ayant pré-approuvé le plan) :
- Decision 2026-12-03 : une couche catégorisée repliée montre le symbole de sa première classe présente dans le cadre, sous le nom de la couche ; plutôt qu'un nom seul, c'est le minimum que demande le ticket (« au moins son symbole »).
- Decision 2026-12-03 : une sortie précédente est nommée « Résultat de l'étape N » (le numéro est celui du journal) plutôt que repliée ou cachée : l'extension n'a pas le catalogue des commandes au moment du geste, et cacher une couche dessinée sur la carte la rendrait illisible. Reconnaissance par le seul nom (forme `N-famille.verbe`), pas par le dossier de travail : une couche renommée par l'utilisateur garde son nom.
- Decision 2026-12-03 : le tableau reste sur la carte (il n'y dessine rien) et dans les sources ; il ne quitte que la légende.

Exemple attendu de la légende repliée : `■ occupation 0`, `■ thème 03`, `▬ Résultat de l'étape 100`, `▮(rampe) mnt` — une ligne chacun.

## Verification

**Commands:**
- `python3 -m unittest discover -s qgis-plugin/tests` -- expected: OK, aucun échec.
- `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat" qgis-plugin\tests\probe_legend_loaded.py` (avec `QT_QPA_PLATFORM=offscreen`, depuis WSL par `powershell.exe`) -- expected: `RÉSULTAT : OK`.
- même commande pour `probe_layout_export.py` et `probe_layout_focus.py` -- expected: `RÉSULTAT : OK` (ou le même verdict qu'avant le changement, consigné s'il diffère pour une raison étrangère).

**Manual checks (if no CLI):**
- `gdal_translate --config GDAL_PDF_DPI 60 -of PNG` du PDF « projet-charge » : chaque ligne de la légende commence par un symbole ; la PNG écrite par la sonde montre les noms (« Résultat de l'étape 100 », pas de « gares-table »).

---
title: "Chaque page de l'atlas PDF situe l'entité dans son terrain, avec une barre d'échelle chiffrée"
type: 'bugfix'
ticket: '4'
created: '2026-12-03'
status: 'built'
baseline_revision: '91c17397d9c21633f7f99f676d969d3517aeaa11'
route: 'full'
route_source: 'auto'
risk: 'low'
review: 'quick'
review_source: 'pinned'
lenses_ran: ['quick']
review_loop_iteration: 0
context: []
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Avec `layout.export_atlas` sur de petits polygones, chaque page est cadrée au ras de l'entité (la marge de QGIS, 0,1, se partage entre les deux côtés : 5 % de chaque côté) et la barre d'échelle garde le segment calculé pour l'emprise de tout le projet (500 m) : sur une page de 220 m, elle fait 909 mm, sort de la page et n'affiche que « 0 ».

**Approach:** Dans l'extension seule, à la mise en page de l'atlas (`mount_atlas`) : une marge de 20 % de l'étendue de l'entité de chaque côté, une échelle plancher de 1:5 000 (une entité minuscule reste dans son terrain), et une barre d'échelle dont la longueur de segment est recalculée à chaque page par QGIS, en mètres.

## Boundaries & Constraints

**Always:** l'export simple `layout.export_pdf` garde son cadrage et sa barre d'avant (seule la mise en page d'atlas change) ; une grande entité garde le cadrage automatique (l'échelle plancher ne fait que dézoomer) ; accès à Qt et QGIS par `qgis.core` / `qgis.PyQt` ; commentaires et docstrings en français.

**Never:** changer le noyau, le catalogue des commandes, les paramètres ou le résultat de `layout.export_atlas` (rejeu identique) ; ajouter un paramètre d'échelle à l'atlas (EU33 : l'atlas n'a pas d'échelle) ; changer le style de la couche de couverture ; ajouter une dépendance.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Parcelle de quelques hectares | 200 × 150 m sur un fond d'image | page à 1:5 000 (1 000 × 800 m), entité centrée, terrain visible autour ; barre « 0 100 200 m » de 30 à 60 mm | No error expected |
| Bâti minuscule | 40 × 30 m | page à 1:5 000, même barre | No error expected |
| Grande entité | 2,5 × 1,5 km | échelle automatique (plus petite que 1:5 000), au moins 10 % d'étendue de marge de chaque côté, entité ≤ 75 % du cadre ; barre « 0 500 1 000 m » | No error expected |
| Export simple | `layout.export_pdf` | cadrage, barre et unités (km dès 1 000 m) d'avant | No error expected |

</frozen-after-approval>

## Code Map

- `qgis-plugin/cassini_qgis/layout_export.py` -- seul fichier de code.
  - `mount_atlas` (~l. 1300) : réglait `setAtlasMargin(0.1)` en mode `Auto`. Sous QGIS 3.44.15, la marge est **totale** (relevé : 10 m de chaque côté pour 200 m avec 0,1). Remplacer par `ATLAS_MARGIN = 0.4` (20 % de chaque côté). Échelle plancher : propriété définie par les données `QgsLayoutObject.DataDefinedProperty.MapScale` = `max(ATLAS_MIN_SCALE, @map_scale)` — relevé sous QGIS réel : QGIS cadre d'abord sur l'entité, puis relit l'échelle sur ce cadrage, centre gardé ; fonctionne au `seekTo` et dans `native:atlaslayouttopdf`.
  - `fit_atlas_scalebar(scalebar)` (nouvelle) : `setSegmentSizeMode(Qgis.ScaleBarSegmentSizeMode.FitWidth)`, `setMinimumBarWidth` / `setMaximumBarWidth` = `ATLAS_BAR_MM` (30, 60 — ces bornes portent sur la barre entière, relevé : 2 segments, 40 mm à 1:5 000), unités `Meters`, libellé « m ». Appelée sur la barre que `compose` a posée (trouvée dans `layout.items()`).
  - `LayoutBackend.compose` (barre l. ~924-937) : NE PAS changer — l'export simple garde `applyDefaultSize` + passage en km.
  - Docstring de `mount_atlas` et paragraphe de la docstring du module sur l'atlas, s'il en a un (sinon une phrase dans « Lisibilité ») : dire marge, plancher, barre recalculée.
- `qgis-plugin/tests/test_layout_export.py` -- tests sans QGIS ; `OutputStepTest` (l. 710) comme modèle de petite classe. `fit_atlas_scalebar` importe `qgis.core.Qgis` : le tester avec un module `qgis.core` de doublure (`unittest.mock.patch.dict(sys.modules, ...)`, comme `tests/test_tracer.py` l. 673 fabrique des modules).
- `qgis-plugin/tests/probe_atlas_framing.py` -- **déjà écrite** pendant l'investigation : fond GeoTIFF synthétique, route, quatre entités ; contrôles page par page (marge ≥ 10 %, part ≤ 75 %, échelle ≥ plancher, barre de 20 à 80 mm, graduations distinctes) puis vrai geste. ÉCHEC sur `91c1739` (part 0,909, barre de 909 à 4 545 mm). Défaut de la sonde à corriger : le « Bâti » (x 4200, y 1200) est dans le « Massif » ; le déplacer hors de lui (par exemple x 5000, y 3000), de même la « Parcelle 7 ha » (y 2000 touche le massif) vers x 800, y 2800.
- `qgis-plugin/tests/probe_atlas.py` -- sonde d'avant (ticket 15) : non-régression.
- `qgis-plugin/README.md` l. 457-471 -- recette manuelle de l'atlas : point 2 à compléter (marge, plancher, barre) et ajouter la nouvelle sonde.

## Tasks & Acceptance

**Execution:**
- [x] `qgis-plugin/cassini_qgis/layout_export.py` -- constantes `ATLAS_MARGIN`, `ATLAS_MIN_SCALE`, `ATLAS_BAR_MM` commentées ; `fit_atlas_scalebar` ; `mount_atlas` règle marge, échelle plancher et barre ; docstrings -- cadrage et barre de chaque page.
- [x] `qgis-plugin/tests/test_layout_export.py` -- classe `AtlasFramingTest` : marge par côté (`ATLAS_MARGIN / 2`) entre 10 et 20 %, plancher 5 000, bornes de la barre dans les 80 mm de la place de la barre, et `fit_atlas_scalebar` sur une barre de doublure (mode FitWidth, bornes, mètres, « m »).
- [x] `qgis-plugin/tests/probe_atlas_framing.py` -- déplacer « Bâti » et « Parcelle 7 ha » hors du massif ; la lancer sous QGIS 3.44.15 (`QT_QPA_PLATFORM=windows`) : RÉSULTAT OK ; relancer `probe_atlas.py` et `probe_layout_export.py` : RÉSULTAT OK.
- [x] `qgis-plugin/README.md` -- recette de l'atlas à jour.

**Acceptance Criteria:**
- Given la reproduction (petits polygones sur un fond d'image), when on exporte l'atlas, then chaque page du PDF, rendue en PNG (`gdal_translate --config GDAL_PDF_DPI 60`, sous-jeu `PDF:n:`) et regardée, montre l'entité avec du terrain autour et une barre d'échelle chiffrée.
- Given la suite de l'extension, when elle tourne, then tous les tests passent, et `check_extension.py` aussi.

## Implementation Notes

- 2026-12-03 (investigation) : pour reproduire et mesurer, un premier jet de `ATLAS_*`, `fit_atlas_scalebar` et du réglage dans `mount_atlas` est déjà dans l'arbre de travail (non commité) ; la sonde le passe (RÉSULTAT OK, pages regardées). L'implémentation le reprend, le relit et le termine selon ce plan.
- 2026-12-03 (implémentation) : constantes commentées, docstrings (module, `mount_atlas`), `AtlasFramingTest` (4 tests), sonde corrigée (« Parcelle 7 ha » en 800, 2800 ; « Bâti » en 5000, 3000), README. Suite 1 223 tests OK, garde propre ; sous QGIS 3.44.15 : `probe_atlas_framing.py`, `probe_atlas.py`, `probe_layout_export.py` RÉSULTAT OK. Relevés : trois petites entités à 1:5 000, cadre 1 000 × 800 m, barre 40 mm « 0 100 200 m » ; massif à 1:17 500, barre 57 mm « 0 500 1 000 m ». Quatre pages rendues en PNG (60 dpi) et regardées : entité centrée dans son terrain, barre entière et chiffrée.

## Plan Change Log

## Review Triage Log

Passe 1 (lentille `quick`, 2026-12-03) — high 0, medium 0, low 2, false 2, maybe-false 0.

| Verdict | Route | Constat | Preuve / action |
|---|---|---|---|
| low | rejeté | Les tests unitaires ne vérifient pas que `mount_atlas` pose marge, échelle plancher et barre | Réel, mais `mount_atlas` exige QGIS ; la sonde `probe_atlas_framing.py` le couvre sous QGIS réel (ÉCHEC sur la base, OK après). Doubler toute la mise en page ajouterait une doublure lourde pour un défaut peu probable. |
| false | — | Bornes 30–60 mm : à certaines échelles (1:13 300 à 1:16 700) QGIS ne trouverait pas de segment rond | Balayage sous QGIS 3.44.15 de 1:5 000 à 1:2 000 000 (pas de 3 %) : barre toujours entre 30 et 60 mm (1:15 000 → 400 m par segment, 53 mm). QGIS prend un multiple de 10ⁿ, pas seulement 1-2-5. |
| low | patch | Sonde, contrôle 3 : la docstring promet « la dernière non nulle », le code teste `unitsPerSegment() > 0` | Corrigé : la dernière graduation écrite doit différer de la première (« 0 »). |
| false | — | Rien ne montre que les pages ont été rendues en PNG et regardées | Fait dans la session : quatre pages rendues par `gdal_translate` (60 dpi, `PDF:n:`) et regardées — entité centrée dans son terrain, barre « 0 100 200 m » ou « 0 500 1 000 m » entière ; le PDF d'avant montrait une barre noire hors page marquée « 0 ». |

Vérification après correctif : 1223 tests OK ; `check_extension.py` propre ; `probe_atlas_framing.py`, `probe_atlas.py`, `probe_layout_export.py` : RÉSULTAT : OK sous QGIS 3.44.15 (`QT_QPA_PLATFORM=windows`).

## Design Notes

Décisions du 2026-12-03 (points ouverts tranchés par l'agent, plan pré-approuvé par le propriétaire) :
- Decision 2026-12-03 : marge de 20 % de l'étendue de chaque côté (haut de la fourchette du ticket) : l'entité occupe au plus 71 % du cadre.
- Decision 2026-12-03 : échelle plancher 1:5 000 (cadre de 1 000 × 800 m en A4) : une parcelle de quelques hectares en occupe environ un cinquième, un bâti reste visible ; c'est l'échelle courante d'un plan de situation.
- Decision 2026-12-03 : barre d'atlas toujours en mètres : QGIS garde une seule unité pour toutes les pages, et les graduations groupées par milliers (« 2 000 ») restent lisibles sur une grande page, alors qu'en km une petite page écrirait « 0,1 ».
- Decision 2026-12-03 : rejeu — le résultat de `layout.export_atlas` ne change pas ; seul le dessin du PDF change, aucun journal ne diverge.

## Verification

**Commands:**
- `python3 -m unittest discover -s qgis-plugin/tests` -- expected: OK.
- `python3 qgis-plugin/tests/check_extension.py` -- expected: succès.
- `powershell.exe -NoProfile -Command '$env:QT_QPA_PLATFORM="windows"; & "C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat" "<chemin Windows>\qgis-plugin\tests\probe_atlas_framing.py"'` -- expected: `RÉSULTAT : OK` ; idem `probe_atlas.py`, `probe_layout_export.py`.

**Manual checks (if no CLI):**
- Les quatre pages du PDF imprimé par la sonde, rendues en PNG : entité au centre avec du terrain autour, barre « 0 100 200 m » (« 0 500 1 000 m » pour le massif) entière sous la carte.

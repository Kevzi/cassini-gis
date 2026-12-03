---
title: "La légende du PDF : atlas filtré par page, image RVB sans carré rouge, bornes de rampe arrondies"
type: 'bugfix'
ticket: '10'
created: '2026-12-03'
status: 'built'
baseline_revision: 'f3a26b9bec5c52145b14b03eee0da648c9489972'
route: 'oneshot'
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

**Problem:** Trois défauts de la légende repliée du PDF, relevés par la sonde du projet chargé : chaque page d'atlas cite les 25 couches du projet, même absentes du cadre (le repli lève le filtre sur la carte) ; une image RVB repliée ne montre qu'un carré rouge (sa première bande) ; la rampe d'un MNT écrit ses bornes avec six décimales (« 1 326,349731 »).

**Approach:** Dans `layout_export.py` : (1) `mount_atlas` remet le filtre de la légende sur la carte après le repli, et QGIS le recalcule à chaque page ; (2) `collapse_legend` ne garde aucun nœud d'une image en couleurs (`is_color_image`, rendu `multibandcolor`) et lui laisse son titre ; (3) les bornes d'une rampe (raster gris ou pseudo-couleur, sans légende de Cassini ni libellés de bornes posés) s'écrivent avec deux chiffres significatifs sur leur écart (`ramp_decimals`, 0 à 4 décimales) : par un clone en mémoire dessiné à la place du raster dans l'export simple (`rounded_ramp_clone`), et, pour l'atlas, par des réglages posés sur la couche le temps du montage et reposés par `MountedAtlas.remove` (`round_ramps_for_atlas`).

Decision (2026-12-03) : l'atlas ne peut pas dessiner de clone : l'algorithme d'atlas de QGIS copie la mise en page et n'y retrouve que les couches du projet (relevé sous 3.44.15 : le clone retombe sur la couche d'origine, bornes à six décimales). D'où les réglages posés puis reposés ; la sonde vérifie que la couche du projet retrouve les siens.

Decision (2026-12-03) : résultat des gestes inchangé (rejeu identique, AD-11) ; aucune couche du projet ne garde de changement après l'export. Une légende repliée de l'atlas peut perdre une couche dont la classe gardée est absente de la page, et l'image RVB n'y figure pas : limite notée au deferred-work.

</frozen-after-approval>

## Implementation Notes

Route `oneshot` : une centaine de lignes dans `layout_export.py`, tests de `ramp_decimals`, contrôles [bogue 10] dans la sonde du projet chargé.

- Surprises : `setLegendSettings` prend possession de l'objet passé ; repasser celui que rend `legendSettings()` fait planter QGIS (accès mémoire) : une copie (`QgsColorRampLegendNodeSettings(settings)`) est passée. De même, dans la sonde, `n.settings().numericFormat()` sur un temporaire plantait : les réglages sont tenus dans une variable. Premier essai pour l'atlas : clones prêtés au registre du projet ; l'export de l'atlas perdait alors l'ombrage et le MNT de sa légende : abandonné pour les réglages posés et reposés.
- Sonde (`probe_pdf_charge.py`) : légende A3 et A4 portrait (image RVB sans symbole, bornes de rampe d'au plus deux décimales), légende de chaque page d'atlas (couches citées, chacune avec un objet dans le cadre de la page, moins que tout le projet), réglages du MNT reposés après l'atlas ; le contrôle du bogue 1 accepte l'image RVB sans symbole et compare les couches par leur nom (un clone a un autre id). Code d'avant : huit ÉCHEC [bogue 10] (« ortho-2024 » avec un nœud, bornes « -29,654203 » et « 1 326,349731 », 27 couches sur chaque page d'atlas). Après : tous OK.
- PNG regardés : A3, « ortho-2024 » sans carré, MNT « 1 326 / -30 » ; atlas « Massif boisé » écrit par le vrai geste, légende de 9 lignes (sites, chemins, routes, voie ferrée, résultats 103 et 104, limites, ombrage, MNT « 1 326 / -30 »), les autres couches absentes.
- 1233 tests unitaires verts, garde propre, aucun `.aux.xml` dans `fixtures/`.

- Après relecture : réglages reposés dans une seule garde de la pose jusqu'au montage, et avant le retrait de la mise en page dans `remove` (`restore_ramps`, couche par couche) ; rampe pseudo-couleur retenue seulement interpolée, bornes lues sur la rampe ; relevé de référence du MNT pris avant tout atlas ; contrôle des décimales selon le séparateur décimal de la langue. Sonde relancée : 58 contrôles OK, `RÉSULTAT : OK` ; page d'atlas « Parcelle 7 ha » regardée (sites, chemins, routes, résultat 103, limites, forêts, ombrage, MNT « 1 326 / -30 »).

## Review Triage Log

**Passe 1 (2026-12-03, lentille `quick`)** — high 0, medium 2, low 7, false 0, maybe-false 0 ; un rejeté.

| # | Constat | Verdict | Route | Preuve / action |
|---|---------|---------|-------|-----------------|
| 1 | `mount_atlas` : une erreur entre la pose et le montage laisse les réglages arrondis sur la couche du projet | medium | patch | Une seule garde `try/except BaseException` de `compose` à `addLayout`, qui repose (`restore_ramps`). |
| 2 | `remove` : la remise suit `removeLayout` et se perd s'il échoue ; une couche détruite arrête la boucle | medium | patch | Remise d'abord, `removeLayout` en `finally` ; `restore_ramps` passe une couche détruite ou au rendu changé. |
| 3 | Chemins d'échec : remise sans contrôle de `None` | low | patch | Même `restore_ramps` partout. |
| 4 | Sonde : la référence du MNT relevée après un premier atlas | low | patch | Relevée dans `loaded()`, avant tout montage. |
| 5 | Docstring de `ramp_decimals` : « 0,85 » pour 0 à 1 | low | patch | Exemple corrigé (0,12 à 0,85). |
| 6 | Sonde : « deux décimales au plus » alors que le code en admet quatre | low | patch | Contrôle et docstring limités à la rampe du MNT (écart de 1 355 m : zéro décimale attendue). |
| 7 | Sonde : regex dépendante de la langue | low | patch | Décimales comptées après `QLocale().decimalPoint()`. |
| 8 | Contrôle du bogue 1 par nom, plus par id | low | rejeté | Noms uniques dans le projet de la sonde ; le clone garde le nom, pas l'id. |
| 9 | Pseudo-couleur par classes clonée pour rien ; bornes lues sur la classification | low | patch | Seule une rampe `Interpolated` est retenue ; bornes `minimumValue`/`maximumValue` de la rampe. |

## Verification

**Commands:**
- `python3 -m unittest discover -s qgis-plugin/tests` -- expected: tout vert
- `python-qgis-ltr.bat qgis-plugin\tests\probe_pdf_charge.py` (QGIS 3.44.15, `QT_QPA_PLATFORM=windows`) -- expected: `RÉSULTAT : OK`, contrôles [bogue 10] OK

**Manual checks (if no CLI):**
- PNG A3 et pages d'atlas : légende sans carré rouge pour l'image, bornes arrondies, atlas limité à ce que la page dessine.

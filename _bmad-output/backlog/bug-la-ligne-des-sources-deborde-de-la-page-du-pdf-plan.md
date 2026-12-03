---
title: "La ligne des sources du PDF tient dans son cadre, abrégée au besoin"
type: 'bugfix'
ticket: '9'
created: '2026-12-03'
status: 'built'
baseline_revision: '98573a1486b653bd63127434ef21231a67906829'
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

**Problem:** Sur un projet d'une vingtaine de fichiers et quelques résultats, la ligne des sources du PDF (cadre de hauteur fixe, police fixe) passe sur trois à sept lignes et sort par le bas de la page : la fin est coupée.

**Approach:** Dans `LayoutBackend.compose` (seule mise en page, export simple et atlas), après la pose de l'étiquette des sources, `fit_sources` mesure la hauteur qu'il faut au texte renvoyé à la ligne dans la largeur du cadre ; tant qu'il déborde, la police descend d'un point jusqu'à 6 pt (rapportés à la page) ; s'il déborde encore, le texte garde ses premières entrées et finit par « … et N autres » (recherche du plus grand nombre d'entrées qui tient).

Decision (2026-12-03) : seule la ligne imprimée change ; le résultat du geste (`sources`, `source_details`, `truncated`) et le texte passé au fond (`describe_sources`) ne changent pas : un journal d'avant se rejoue sans divergence (AD-11). Aucun avertissement nouveau dans `warnings` (il ferait diverger les journaux d'avant, voir le bogue 2 au deferred-work).

Decision (2026-12-03) : coupure de la liste aux virgules hors des parenthèses (« mnt.tif (5 m, fichier du …) » reste entière) ; un nom de fichier qui contient lui-même « , » serait compté pour deux entrées dans « N autres » : accepté, la liste exacte reste dans le résultat.

</frozen-after-approval>

## Implementation Notes

Route `oneshot` : une soixantaine de lignes dans `layout_export.py`, tests des fonctions pures, contrôle [bogue 9] dans la sonde du projet chargé.

- `layout_export.py` : `split_sources`, `abridged_sources` (« … et N autres » ; aucune entrée gardée : « Sources : N (liste trop longue pour la page) »), `longest_fitting`, `wrap_words`, `text_height`, `fit_sources` ; appelée pour la ligne des sources avec ou sans pied de page.
- Surprise de mesure (QGIS 3.44.15, `QT_QPA_PLATFORM=windows`) : `QgsTextRenderer.wrappedText` dans un contexte à la résolution de l'écran (`createRenderContextForLayout(layout, None)`) compte 6 lignes où le PDF A4 portrait en a 7 (arrondi des petites polices) ; à 300 dpi il compte juste en portrait mais une de moins en A4 paysage (« autres » renvoyé seul à la ligne). Une coupure aux espaces selon `QgsLayoutUtils.textWidthMM` reproduit les coupures du portrait mot pour mot. `text_height` prend le plus grand des deux comptes, la seconde sur 97 % de la largeur ; PDF regardés à 200 dpi sur les six exports et l'atlas : tout tient.
- Sonde : `check_sources` (bogue 9) sur les six exports simples et une page d'atlas, mesure de QGIS à 300 dpi. Code d'avant : sept ÉCHEC (27,7 mm pour 14,1 mm en A3, 37,5 pour 13,0 en A4 portrait, 26,3 pour 10,0 en A4 paysage et atlas). Après : sept OK ; PNG regardés : A3 trois lignes en 8 pt (`points(6)` de la page A3) finissant par « … et 2 autres », A4 paysage et atlas quatre lignes « … et 3 autres », A4 portrait cinq lignes « … et 7 autres », rien sous le cadre.

- Après relecture : « … et 1 autre » au singulier ; la sonde compte les lignes au plus large du moteur de QGIS à 300 dpi et d'une coupure aux espaces selon `textWidthMM`, écrite dans la sonde ; `SourcesFitTest` remis avant le bloc `__main__`. Unitaires verts, garde propre, sonde relancée : sept OK [bogue 9], `RÉSULTAT : OK`.

## Review Triage Log

**Passe 1 (2026-12-03, lentille `quick`)** — high 0, medium 1, low 5, false 0, maybe-false 0 ; deux rejetés.

| # | Constat | Verdict | Route | Preuve / action |
|---|---------|---------|-------|-----------------|
| 1 | « … et 1 autres » quand une seule entrée est ôtée | low | patch | `SOURCES_ONE_MORE` (« … et 1 autre ») ; test ajouté. |
| 2 | La sonde ne mesure qu'avec le moteur à 300 dpi, celui qui comptait une ligne de moins en A4 paysage | medium | patch | Sonde : plus large de ses deux comptes (moteur à 300 dpi, coupure aux espaces `textWidthMM`), code écrit dans la sonde, pas importé. Sept OK. |
| 3 | `SourcesFitTest` défini après `unittest.main()` | low | patch | Bloc `__main__` remis en dernier. |
| 4 | Le texte de repli (aucune entrée gardée, une seule entrée) n'est pas mesuré | low | rejeté | Il faudrait une seule source plus longue que trois lignes de la page ; la plus petite police est déjà posée, rien de plus simple à faire. |
| 5 | Notes : A3 « 9 pt » faux | low | patch | `points(6)` = 8 pt en A3 ; note corrigée. |
| 6 | `text_height` suppose une taille en points | low | rejeté | `label()` pose toujours des points ; aucun autre appelant. |

## Verification

**Commands:**
- `python3 -m unittest discover -s qgis-plugin/tests` -- expected: tout vert
- `python-qgis-ltr.bat qgis-plugin\tests\probe_pdf_charge.py` (QGIS 3.44.15, `QT_QPA_PLATFORM=windows`) -- expected: `RÉSULTAT : OK`, sept contrôles [bogue 9]

**Manual checks (if no CLI):**
- Bas de page des PDF rendus à 200 dpi : la ligne des sources entière dans son cadre, « … et N autres » au besoin.

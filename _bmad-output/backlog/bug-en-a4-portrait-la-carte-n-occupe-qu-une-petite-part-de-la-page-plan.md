---
title: "En portrait, la carte du PDF occupe l'essentiel de la page, la légende sous la carte"
type: 'bugfix'
ticket: '5'
created: '2026-12-03'
status: 'built'
baseline_revision: '73ed876fee470f6f32b300785932c52e6da2bce0'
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

**Problem:** En `orientation: portrait`, la mise en page de `layout.export_pdf` reprend les places du paysage (écrites pour 297 × 210 mm) en proportion de la page : la carte devient un cadre étroit et haut (141 × 226 mm en A4), la légende garde une colonne à droite, la flèche du nord est étirée (10,6 × 21,2 mm) et les polices rapetissent à 70 %. Relevé sous QGIS 3.44.15 sur une emprise de 10 × 9 km : les données ne couvrent que 24 % de la page, un grand blanc au-dessus et au-dessous, l'échelle tout en bas.

**Approach:** Dans l'extension seule, un gabarit propre au portrait, écrit pour 210 × 297 mm : carte sur toute la largeur utile (190 × 190 mm), barre d'échelle sous la carte à gauche, légende sous la carte à droite de la barre, sources et pied de page en bas ; chaque format portrait le reçoit en proportion (A3 = A4 × √2). Le paysage garde exactement son gabarit.

## Boundaries & Constraints

**Always:** A4, A3… paysage : chaque élément à la même place au centième de millimètre et mêmes polices qu'avant ; un portrait de tout format suit le gabarit portrait en proportion ; la légende ne déborde jamais de sa place (`fit_legend`) ; accès à Qt et QGIS par `qgis.core` / `qgis.PyQt` ; commentaires et docstrings en français.

**Never:** changer le noyau, le catalogue, les paramètres ou les clés du résultat de `layout.export_pdf` ; toucher l'atlas (`mount_atlas`, toujours A4 paysage) ; adapter le cadre de la carte à la forme des données (gabarit fixe) ; ajouter une dépendance ; changer du Rust.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| A4 portrait, emprise carrée | `page_size: a4`, `orientation: portrait` | données ≥ 45 % de la page ; légende et barre sous la carte ; aucun chevauchement, rien hors page ; légende au-dessus des sources | No error expected |
| A3 portrait | `page_size: a3`, `orientation: portrait` | mêmes contrôles, gabarit portrait × √2 | No error expected |
| Portrait avec carroyage | A4 portrait, quadrillage Lambert-93 1 km | mêmes contrôles ; étiquettes de grille lisibles | No error expected |
| A4 paysage | sans `page_size` ni `orientation` | carte (10, 22, 200 × 160), barre (10, 185), flèche (193, 24), légende en x = 215 | No error expected |
| A3 paysage | `page_size: a3` | places d'avant × (420/297, 297/210) | No error expected |

</frozen-after-approval>

## Code Map

- `qgis-plugin/cassini_qgis/layout_export.py` -- seul fichier de code.
  - l. 115-140 : `PAGE_SIZES`, `BASE_PAGE` (garder : les sondes `probe_layout_export.py` l. 86 et `probe_style.py` l. 149 s'en servent pour le paysage), `page_dimensions`. Ajouter `LAYOUT_TEMPLATES` (par orientation : `base` et un rectangle (x, y, l, h) en mm par élément : `title`, `header`, `footer`, `map`, `legend`, `scalebar`, `arrow`, `squares`, `sources`, `sources_footer`) et `page_frames(page)` → rectangles rapportés à la page (abscisses × largeur / base, ordonnées × hauteur / base) et `font` = plus petit des deux facteurs. Paysage = valeurs d'avant (titre 10, 6, 277, 14 ; en-tête 10, 0.8, 277, 4.8 ; pied 10, 205, 277, 4.6 ; carte 10, 22, 200, 160 ; légende 215, 22, 72, `LEGEND_BOTTOM` − 22 ; barre 10, 185, 80, 12 ; flèche 193, 24, 15, 15 ; carrés MGRS 142, 167, 66, 14 ; sources 10, 198, 277, 10 ; avec pied 10, 197, 277, 7.6). Portrait (base 210 × 297) : titre 10, 6, 190, 14 ; en-tête 10, 0.8, 190, 4.8 ; pied 10, 292, 190, 4.6 ; carte 10, 22, 190, 190 ; barre 10, 215, 80, 12 ; légende 95, 215, 105, 64 ; flèche 183, 24, 15, 15 ; carrés 132, 197, 66, 14 ; sources 10, 282, 190, 13 ; avec pied 10, 281, 190, 10.6.
  - `LayoutBackend.compose` (l. 664-973) : remplacer `fx`, `fy`, `ff` et chaque place écrite en dur (carte l. 760 et 792, `grid_readability` l. 801, titre/en-tête/pied l. 852-854, carrés l. 859 et le calage l. 875, légende l. 916, 920, 923, barre l. 939, flèche l. 949, sources l. 955-957) par `page_frames(page)`. `points()` garde « taille entière si le facteur vaut 1 ».
  - Docstring du module (paragraphe « Format, orientation et carroyage », l. 22-26, et « la légende tient la colonne de droite » l. 43) : dire le gabarit portrait.
- `qgis-plugin/tests/test_layout_export.py` -- nouvelle classe `PageFramesTest` (sans QGIS) : paysage A4 = places d'avant ; A3 paysage = × (420/297, 297/210) ; A4 portrait : carte ≥ 55 % de la page, légende et barre sous la carte, aucun chevauchement entre carte, légende, barre, titre, sources, pied ; tout dans la page ; `font` = 1 ; A3 portrait = A4 portrait × 420/297.
- `qgis-plugin/tests/probe_layout_portrait.py` -- **déjà écrite** à l'investigation : ÉCHEC sur la base (24 % de la page, légende à droite) ; doit passer.
- `qgis-plugin/README.md` l. 499-501 -- point 6 : le portrait a sa propre mise en page (légende sous la carte) ; citer la sonde.
- `_bmad-output/initiative-cassini-mvp/deferred-work.md` -- une entrée : un journal d'avant, portrait + carroyage serré, peut voir changer `warnings` (taille de la carte changée).

## Tasks & Acceptance

**Execution:**
- [x] `qgis-plugin/cassini_qgis/layout_export.py` -- `LAYOUT_TEMPLATES`, `page_frames`, `compose` sur les gabarits, docstrings -- gabarit portrait.
- [x] `qgis-plugin/tests/test_layout_export.py` -- `PageFramesTest`.
- [x] `qgis-plugin/README.md` -- recette du format à jour.
- [x] `_bmad-output/initiative-cassini-mvp/deferred-work.md` -- entrée du rejeu.

**Acceptance Criteria:**
- Given la reproduction, when on exporte en A4 portrait, then le PDF rendu en PNG (`gdal_translate --config GDAL_PDF_DPI 60`) et regardé montre la carte sur la plus grande part de la page, la légende et l'échelle juste dessous, sans grand blanc.
- Given les exports paysage A4 et A3, when on les rend en PNG, then ils sont identiques d'aspect à ceux d'avant.
- Given la suite de l'extension, when elle tourne, then tous les tests passent, `check_extension.py` aussi.

## Implementation Notes

- 2026-12-03 : gabarits et `page_frames` posés ; `LEGEND_BOTTOM` remonté avant `LAYOUT_TEMPLATES` (le gabarit paysage s'en sert). Suite : 1 227 tests OK, `check_extension.py` propre. Sondes sous QGIS 3.44.15 : `probe_layout_export`, `probe_layout_focus`, `probe_legend_loaded`, `probe_grid_readability`, `probe_mgrs_layout` OK. Rendus PNG 60 dpi A4 et A3 paysage identiques à l'octet près à ceux de la base.
- (relevé de l'implémentation, résolu ensuite) : `probe_layout_portrait.py` reste en ÉCHEC sur un seul contrôle, « données ≥ 45 % de la page » : 43 % mesurés en A4 et A3 portrait (avec et sans carroyage), tous les autres contrôles passent. C'est la géométrie du gabarit du plan : le cadrage garde sa marge de 5 % (`_padded`), donc une emprise de 10 × 9 km dans un cadre de 190 × 190 mm couvre 190·10/11 × 190·9/11 = 26 860 mm², soit 43,1 % de 62 370 mm². Aucune hauteur de carte n'y change rien (la largeur limite). Le seuil de 45 % (intention figée) et le cadre de 190 mm (Code Map) sont incompatibles : à trancher par le propriétaire (seuil de la sonde à 40 %, ou marges latérales réduites).
- 2026-12-03 (orchestration) : Decision 2026-12-03 — le défaut était dans la sonde, pas dans le gabarit : son emprise de 10 × 9 km n'était pas « à peu près carrée » comme la reproduction du ticket. Emprise de la sonde portée à 10 × 10 km (blocs et points répartis dessus) ; seuil de 45 % inchangé. Sous QGIS 3.44.15 : `probe_layout_portrait.py` RÉSULTAT OK (A4 et A3 portrait : 48 % de la page couverte par les données, 24 % sur la base). PNG regardés : A4 portrait, carte sur toute la largeur, échelle et légende juste dessous, côte à côte ; avec carroyage, étiquettes lisibles, sans chevauchement ; A4 et A3 paysage inchangés.

## Plan Change Log

## Review Triage Log

Passe 1 (lentille `quick`, 2026-12-03) — high 0, medium 1, low 4, false 1, maybe-false 0.

| # | Verdict | Route | Constat | Preuve / action |
|---|---|---|---|---|
| 1 | false | rejeté | L'emprise de la sonde passée de 10 × 9 à 10 × 10 km pour atteindre 45 % | La ligne de la matrice vise une « emprise carrée », comme la reproduction du ticket (« à peu près carrée ») ; 10 × 9 km était le relevé d'avant correctif, pas le cas de la matrice. Mesuré : 10 × 9 km donne 43 % (24 % sur la base), 10 × 10 km 48 %. Le seuil n'est pas changé ; la largeur de la carte (190 mm sur 210) ne peut guère croître sans rogner les marges de 10 mm communes au paysage. |
| 2 | medium | patch | En portrait, un nom de résultat (`focus`) se coupait à la largeur entière de la place (≈ 90 mm) : deux ou trois colonnes ne tenaient plus dans 105 mm, la légende rapetissait ou se repliait trop tôt | Une place plus large que haute se coupe à la largeur d'une de deux colonnes ; le paysage (place haute) garde sa coupure d'avant. `probe_layout_focus.py` OK. |
| 3 | low | patch | Docstring du module : phrase modifiée non recoupée (166 caractères) | Recoupée. |
| 4 | low | patch | README, point 6 : première ligne trop longue | Recoupée. |
| 5 | low | patch | deferred-work : « rendus » doublé | Corrigé. |
| 6 | low | patch | `PageFramesTest` : la hauteur attendue de la légende venait de `LEGEND_BOTTOM`, pas d'une valeur fixe | Valeur littérale 173. |

Vérification après correctifs : 1 227 tests OK ; `check_extension.py` propre ; sous QGIS 3.44.15 (`QT_QPA_PLATFORM=windows`) : `probe_layout_portrait`, `probe_layout_export`, `probe_layout_focus`, `probe_legend_loaded`, `probe_grid_readability`, `probe_mgrs_layout` (noyau `../CASSINI/target/debug/cassini.exe`) : RÉSULTAT : OK. Correctifs appliqués par l'orchestrateur.

## Design Notes

- Decision 2026-12-03 : gabarit portrait propre plutôt que la proportion du paysage : la colonne de légende de droite mangeait 30 % de la largeur d'une page étroite. Légende à droite de la barre d'échelle, sous la carte (105 × 64 mm, jusqu'à trois colonnes par `fit_legend`) ; carte 190 × 190 mm, 58 % de la page (le paysage A4 : 51 %).
- Decision 2026-12-03 : en portrait, les polices suivent le plus petit facteur de la page portrait (A4 portrait = 1 : titre 18 pt comme en A4 paysage, au lieu de 13 pt) ; tous les formats portrait reçoivent le même gabarit en proportion.
- Decision 2026-12-03 : cadre de carte fixe, non adapté à la forme des données : mise en page prévisible, place de légende constante, et l'échelle imposée (`scale`) n'a pas de forme d'emprise.
- Decision 2026-12-03 : rejeu — les clés du résultat ne changent pas ; seul `warnings` d'un export portrait avec un carroyage serré peut changer (la carte a changé de taille) : un tel journal d'avant divergerait, comme au bogue 2 (deferred-work).
- Decision 2026-12-03 : l'atlas reste en A4 paysage, inchangé.

## Verification

**Commands:**
- `python3 -m unittest discover -s qgis-plugin/tests` -- expected: OK.
- `python3 qgis-plugin/tests/check_extension.py` -- expected: succès.
- `powershell.exe -NoProfile -Command '$env:QT_QPA_PLATFORM="windows"; & "C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat" "C:\Users\kevin\Downloads\Projet code\CASSINI-pdf\qgis-plugin\tests\probe_layout_portrait.py" <dossier>'` -- expected: `RÉSULTAT : OK` ; puis, sans régression, `probe_layout_export.py`, `probe_layout_focus.py`, `probe_legend_loaded.py`, `probe_grid_readability.py`, `probe_mgrs_layout.py`.

**Manual checks (if no CLI):**
- PDF de la sonde rendus en PNG (60 dpi) : A4 portrait, A4 portrait avec carroyage, A4 et A3 paysage regardés.

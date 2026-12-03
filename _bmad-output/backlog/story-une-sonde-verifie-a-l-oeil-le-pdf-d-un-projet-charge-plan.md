---
title: "Une sonde vérifie à l'œil le PDF d'un projet chargé, rendu avec les vraies polices"
type: 'chore'
ticket: '6'
created: '2026-12-03'
status: 'built'
baseline_revision: 'adc8fee7e383fe4978cce1547bf2df80054a8016'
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

**Problem:** Les cinq défauts de lisibilité du PDF (bugs 1 à 5) ont passé toutes les sondes : petits projets, pas de carroyage raisonnables, contrôles sur des valeurs, rendu hors écran où le texte sort en pavés noirs. Rien ne dit ce qu'est un « PDF vérifié ».

**Approach:** Une sonde unique sous QGIS réel (`QT_QPA_PLATFORM=windows`) construit un projet chargé et réaliste (25 couches ou plus, environ 60 km), exporte A3 paysage, A4 portrait, carroyage UTM serré et raisonnable, graticule et atlas de petites entités, écrit une PNG par page et contrôle ce qui se mesure ; une ligne de `CLAUDE.md` §8 définit le « PDF vérifié ».

## Boundaries & Constraints

**Always:** sonde manuelle (nom `probe_*`, hors `unittest`) ; données synthétiques écrites en temporaire, rien hors dépôt ; les gestes réels (`layer.add`, `layout.export_pdf`, `mount_atlas`, `layout.export_atlas`) ; chaque contrôle porte le numéro du bug qu'il garde ; elle tourne aussi sur le code d'avant les bugs (aucune constante nouvelle lue sans repli) ; commentaires en français.

**Never:** changer le code de l'extension ou du noyau ; affaiblir ou remplacer les cinq sondes des bugs ; ajouter une dépendance ; écrire dans `fixtures/`.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Code corrigé | projet chargé, sept exports | `RÉSULTAT : OK`, PDF et PNG écrits | No error expected |
| Code d'avant (`c9f9781`) | même sonde | `RÉSULTAT : ÉCHEC`, au moins un contrôle en échec pour chacun des bugs 1 à 5 | No error expected |
| Geste refusé | erreur du geste | contrôle en échec, la sonde continue | ligne d'échec nommée |

</frozen-after-approval>

## Code Map

- `qgis-plugin/tests/probe_legend_loaded.py` (bug 1) -- reprendre : espion sur `QgsLayoutExporter.exportToPdf` relevant la légende (`model.layerLegendNodes`, symboles non `QgsSimpleLegendNode`), `TECHNICAL`, tableau `None?field=…`, sorties « 100-analysis.dissolve ».
- `qgis-plugin/tests/probe_grid_readability.py` (bug 2) -- relevé des grilles (`intervalX`, `FrameAnnotationsOnly`, `annotationEnabled`, `lineSymbol().width()`), `DEFAULT_WIDTH` d'une grille neuve ; contrôle raisonnable (une grille, trait par défaut, aucun avertissement).
- `qgis-plugin/tests/probe_layer_add_surface.py` (bug 3) -- GeoPackage de polygones écrit par `QgsVectorFileWriter`, ajouté par `layer_add.LayerAddGesture(schedule=lambda fn: fn())` ; ordre de l'arbre, alpha du remplissage.
- `qgis-plugin/tests/probe_atlas_framing.py` (bug 4) -- `layout_export.mount_atlas(coverage, title, field)` (même signature sur `c9f9781`), `atlas.seekTo`, marge ≥ 10 %, part ≤ 75 %, `getattr(layout_export, "ATLAS_MIN_SCALE", 1)`, barre 20–80 mm, graduations ; geste `analysis.ProcessingGesture(analysis.ALGORITHMS["layout.export_atlas"])` avec `QgsNativeAlgorithms`.
- `qgis-plugin/tests/probe_layout_portrait.py` (bug 5) -- relevé des places après export (`positionWithUnits`), `data_share` ≥ 45 %, légende et barre sous la carte, chevauchements, légende au-dessus des sources.
- `CLAUDE.md` §8 -- ajouter la ligne du « PDF vérifié ».
- Ne pas toucher : `qgis-plugin/cassini_qgis/**`, les sondes existantes.

## Tasks & Acceptance

**Execution:**
- [x] `qgis-plugin/tests/probe_pdf_charge.py` -- nouvelle sonde : projet UTM 31N (EPSG:32631) de 60 × 60 km écrit en temporaire : image RVB et MNT synthétiques (GeoTIFF par `osgeo.gdal`), ombrage (`gdal.DEMProcessing`), 6 surfaces catégorisées de 30 classes, surfaces simples, réseau dense (routes, chemins, voie ferrée, rivières), points étiquetés, tableau sans géométrie, trois sorties « N-famille.verbe », couverture de petites entités ; puis un GeoPackage de polygones couvrant l'emprise par `layer.add` ; ≥ 25 couches. Exports : A3 paysage, A4 portrait, UTM 1 km, UTM 10 km, graticule 0,01°, atlas (pages par `mount_atlas`, PDF par le geste). PNG à côté de chaque PDF (`renderPageToImage` pour les exports simples ; pour l'atlas, une par page). Dossier de sortie en argument. -- garde les cinq défauts d'un coup, sous les vraies polices.
- [x] `CLAUDE.md` -- ligne §8 : un PDF « vérifié » = rendu sous QGIS réel avec les vraies polices, sur un projet chargé, converti en image et regardé (légende, étiquettes, carroyage, ordre des couches). -- AC 3.
- [x] lancer la sonde sur une copie de `c9f9781` (worktree temporaire hors des dossiers du dépôt) puis sur le code corrigé ; rendre les PDF en PNG par `gdal_translate` et les regarder ; consigner dans Implementation Notes.

**Acceptance Criteria:**
- Given la sonde, when elle tourne sur `c9f9781`, then elle échoue sur au moins un contrôle de chacun des bugs 1 à 5.
- Given la sonde, when elle tourne sur le code corrigé, then `RÉSULTAT : OK` et les PNG sont regardés (constat ici).
- Given `CLAUDE.md`, then la règle du « PDF vérifié » figure au §8.
- Given la suite de l'extension et `check_extension.py`, when elles tournent, then tout passe.

## Implementation Notes

- 2026-12-03 : implémenté directement par l'agent de construction (pas de sous-agent d'implémentation : la sonde dépend de QGIS sous Windows, lancé depuis cette session). Fichiers : `qgis-plugin/tests/probe_pdf_charge.py` (nouveau), `CLAUDE.md` §8 (une ligne). Aucun code de l'extension touché.
- Projet de la sonde : 26 couches (3 rasters, 10 surfaces, 4 réseaux, 3 couches de points, un tableau, les limites ajoutées par `layer.add`, une couverture de sites, trois sorties), chaque couche dans son GeoPackage ou GeoTIFF sous `<dossier>/donnees`. PNG rendues par `gdal.Translate` (GDAL de QGIS, `GDAL_PDF_DPI=60`), une par page.
- Decision 2026-12-03 : `MIN_LABEL_GAP_MM` = 6 mm et non 8 mm comme prévu aux Design Notes : le graticule corrigé laisse 9,5 mm en x, l'UTM 11,8 mm ; l'ancien code 1,9 à 2,7 mm. 6 mm sépare franchement les deux sans dépendre du détail de la règle d'étiquettes.
- Deux défauts de la sonde corrigés en route (pas du code) : les limites débordaient de 500 m et les chemins de 2,5 km hors de l'emprise de 60 km, la part de page des données tombait à 44 % (même cause que l'emprise 10 × 9 km du bug 5). Tout tient maintenant dans l'emprise : 48 %.
- Sur `c9f9781` (worktree temporaire `C:\Users\kevin\AppData\Local\Temp\cassini-avant`, retiré ensuite), même sonde : `RÉSULTAT : ÉCHEC`, « Bogues en échec : 1, 2, 3, 4, 5 » — bug 1 : sorties sans symbole et sous leur nom de fichier, tableau présent ; bug 2 : étiquettes à 2,4 mm (UTM) et 1,9 mm (graticule), trait 0,3 mm ; bug 3 : limites au-dessus des points et des lignes, alpha 255 ; bug 4 : entité sur 91 % du cadre, barre de 1 à 68 m de long ; bug 5 : 26 % de la page, légende à droite de la carte.
- Sur le code corrigé : `RÉSULTAT : OK` (bogues en échec : aucun). PNG regardées : A3 paysage, légende de 25 lignes symbole + nom (« Résultat de l'étape 100/101/102 », pas de « comptages »), limites en voile léger sous le réseau, villages et sommets étiquetés lisibles ; A4 portrait, carte sur toute la largeur, barre et légende (trois colonnes) dessous ; UTM 1 km, quadrillage gris fin, étiquettes tous les 5 km sans chevauchement ; UTM 10 km, grille noire d'avant ; graticule 0,01°, étiquettes tous les 0,05° ; atlas, quatre pages, entité au centre avec son terrain, barres « 0 100 200 m » et « 0 500 1 000 m ». Sur `c9f9781` : aplat rose opaque sur toute la carte, légende en noms seuls, étiquettes de 1 km collées en bandeau noir.
- Défauts restants vus sur les PNG (hors des bugs 1 à 5) : la ligne des sources (26 fichiers) passe sur quatre lignes et sort de la page, la fin coupée, sur toutes les pages ; les sorties de plans précédents sont dessinées opaques en tête et masquent villages et étiquettes ; la légende de l'atlas montre les 25 couches sur chaque page, même absentes du cadre ; un raster RVB replié montre un carré rouge (sa bande rouge) ; la rampe du MNT affiche six décimales (« 1 326,349731 »).
- Vérification : `python3 -m unittest discover -s qgis-plugin/tests` OK (1 227) ; `check_extension.py` : propre.

## Plan Change Log

## Review Triage Log

Passe 1 (lentille `quick`, 2026-12-03) — high 0, medium 1, low 6, false 0, maybe-false 0 ; un constat rejeté (édite le plan).

| Verdict | Route | Constat | Preuve / action |
|---|---|---|---|
| low | patch | `layer.add` refusé ou `mount_atlas` en erreur arrêtent la sonde au lieu d'un échec nommé (ligne 3 de la matrice) | Vérifié (`assert`, appel nu). Corrigé : `check(3, …)` et la sonde continue ; `mount_atlas` sous `try`, échec rangé au bogue 4. |
| medium | patch | Une sonde coupée par le délai de 15 min pouvait conclure `OK` ; le rappel `run(index + 1)` n'était pas protégé | Vérifié. Corrigé : contrôle final « tous les exports ont répondu » (6 PDF et réponse de l'atlas), rappel sous `protect`. |
| low | patch | La légende n'est pas comparée aux couches dessinées : une couche absente passerait | Corrigé : chaque couche spatiale du projet doit figurer dans la légende. Le contrôle « repliée » n'est pas ajouté : le symbole par couche est ce que garde le bug 1. |
| low | patch | `check_portrait` lève `KeyError`/`TypeError` si un élément manque, rangé au bogue 0 | Corrigé : contrôle « éléments présents » du bogue 5 d'abord. |
| low | patch | Docstring : 27 couches annoncées, 26 construites | Corrigé (26). |
| low | patch | Commentaire de `MIN_LABEL_GAP_MM` : son raisonnement donne ~10 mm, pas 6 | Corrigé : le commentaire donne la vraie origine (seuil de séparation relevé, 1,9–2,7 mm contre 9,5–13 mm). |
| low | patch | Sonde et plan ajoutés en mode 100755 | Corrigé à l'ajout (`git update-index --chmod=-x`). |
| — | rejeté | Écarts du plan (PNG par `gdal.Translate`, seuil 6 mm) non portés au Plan Change Log | Correctif = éditer le plan de ce build : rejeté par la règle de tri ; les deux écarts sont consignés aux Implementation Notes. |

Vérification après correctifs : sonde sur le code corrigé `RÉSULTAT : OK` (tous les exports ont répondu, 6 PDF) ; sur `c9f9781` (worktree temporaire recréé puis retiré) `RÉSULTAT : ÉCHEC`, bogues 1, 2, 3, 4, 5 ; suite de l'extension et garde relancées.

## Design Notes

Contrôles par bug (mesurables, valables sur les deux versions du code) :
- [bug 1] A3 paysage et A4 portrait : légende repliée et chaque couche dessinée y a ≥ 1 symbole ; aucun tableau ; aucun nom `^\d+-famille.verbe`.
- [bug 2] UTM 1 km et graticule 0,01° : la grille étiquetée a un écart ≥ 8 mm sur la page (pas converti dans le système de la grille, rapporté à la largeur du cadre) ; sous 5 mm d'écart de lignes, trait plus fin que celui d'une grille neuve. UTM 10 km : une grille, étiquetée, trait par défaut, aucun avertissement.
- [bug 3] la couche ajoutée n'est au-dessus d'aucune couche de points ou de lignes visible, et son remplissage n'est pas opaque.
- [bug 4] chaque page d'atlas : marge ≥ 10 %, part ≤ 75 %, barre 20–80 mm, graduations distinctes ; le geste écrit un PDF du bon nombre de pages.
- [bug 5] A4 portrait : données ≥ 45 % de la page, légende et barre sous la carte, rien hors page ni chevauché, légende au-dessus des sources.

Decision 2026-12-03 : projet en UTM 31N (et non Lambert-93) pour que le carroyage UTM serré soit dans le système du projet, comme sur le terrain ; le graticule couvre le cas géographique.
Decision 2026-12-03 : le seuil de 8 mm entre étiquettes vient de la règle du bug 2 (sept chiffres à 0,556 em plus 1,5 mm de marge pour l'axe le plus chargé, ~8 mm) ; l'ancien code étiquetait tous les 3 mm.

## Verification

**Commands:**
- `python3 -m unittest discover -s qgis-plugin/tests` -- expected: OK.
- `python3 qgis-plugin/tests/check_extension.py` -- expected: succès.
- `powershell.exe -NoProfile -Command '$env:QT_QPA_PLATFORM="windows"; & "C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat" "<chemin Windows>\qgis-plugin\tests\probe_pdf_charge.py" <dossier>'` -- expected: `RÉSULTAT : OK` ; sur `c9f9781`, `RÉSULTAT : ÉCHEC` avec les bugs 1 à 5 en échec.

**Manual checks (if no CLI):**
- `gdal_translate --config GDAL_PDF_DPI 60 -of PNG` de chaque PDF (pages de l'atlas par `PDF:n:`), regardés : légende, étiquettes, carroyage, ordre des couches.

---
id: 6
type: story
title: "Une sonde vérifie à l'œil le PDF d'un projet chargé, rendu avec les vraies polices"
parent: none
covers: []
after: [1, 2, 3, 4, 5]
assignee: ""
refined: true
hitl: false
risk: low
---

# Une sonde vérifie à l'œil le PDF d'un projet chargé, rendu avec les vraies polices

## Description

Les cinq défauts de lisibilité du PDF (bugs 1 à 5 du backlog) ont passé toutes les sondes : elles exportaient des projets de 2 à 10 couches, aux pas de carroyage raisonnables, et vérifiaient surtout des valeurs (fichier, nombre de pages, échelle, format), sous `QT_QPA_PLATFORM=offscreen` où le texte du PDF sort en pavés noirs. Une sonde doit exporter, sous QGIS réel et avec les vraies polices, les PDF d'un projet chargé et réaliste, et les rendre en images à regarder ; et les règles de travail doivent dire ce qu'est un « PDF vérifié ».

## Approach

- Une sonde (`qgis-plugin/tests/probe_pdf_charge.py`) qui construit un projet chargé : 25 couches ou plus (image, MNT et ombrage, surfaces, réseau dense, points étiquetés, un tableau sans géométrie, une couche de polygones ajoutée par `layer.add`, des résultats de plans précédents), emprise d'environ 60 km ; puis exporte : la carte en A3 paysage, la même en A4 portrait, un carroyage UTM serré et un carroyage raisonnable, un graticule, un atlas de petites entités.
- Lancée avec `QT_QPA_PLATFORM=windows` (vraies polices) ; chaque PDF rendu en PNG (`gdal_translate`, 60 dpi) à côté, et des contrôles automatiques là où c'est mesurable (symboles dans la légende, nombre d'étiquettes du carroyage, part de page occupée par la carte, marge de l'atlas, ordre des couches).
- Une ligne dans `CLAUDE.md` §8 : un PDF « vérifié » est un PDF rendu sous QGIS réel avec les vraies polices, sur un projet chargé, converti en image et regardé (légende, étiquettes, carroyage, ordre des couches compris).

## Acceptance Criteria

1. **Given** la sonde, **When** elle tourne sur le code d'avant les bugs 1 à 5, **Then** elle échoue sur chacun des cinq défauts.
2. **Given** la sonde, **When** elle tourne sur le code corrigé, **Then** elle passe, et les PNG produits ont été regardés (constat consigné dans le plan).
3. **Given** `CLAUDE.md`, **Then** la règle du « PDF vérifié » y figure.

## References

- parent — none
- bugs 1 à 5 de `_bmad-output/backlog/`
- `qgis-plugin/tests/probe_layout_export.py`, `probe_layout_focus.py`, `probe_atlas.py`

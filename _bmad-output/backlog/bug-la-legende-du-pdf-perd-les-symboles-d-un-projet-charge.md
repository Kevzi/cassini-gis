---
id: 1
type: bug
title: "La légende du PDF perd tous les symboles dès que le projet compte beaucoup de couches"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: medium
severity: P2
---

# La légende du PDF perd tous les symboles dès que le projet compte beaucoup de couches

## Description

Sur un projet d'une vingtaine de couches ou plus, la légende de `layout.export_pdf` ne montre plus que des noms de couches, sans aucun symbole : on ne sait plus quel trait ou quel point correspond à quoi. Elle cite aussi les tableaux sans géométrie (CSV ouverts avec `table`) et les couches de résultat des plans précédents sous leur nom technique (« 100-analysis.dissolve »). La légende doit garder au moins un symbole par couche dessinée, et ne citer que ce qui est dessiné.

## Reproduction

1. QGIS 3.44.15, projet de 20 couches ou plus (par exemple le projet de 60 couches du ticket 5.50), dont un tableau CSV ouvert avec `table`.
2. Enchaîner quelques analyses (`analysis.buffer`, `analysis.dissolve`), puis `layout.export_pdf` {"title": "Carte"}.
3. Constaté : légende en noms seuls, sans symbole ; le tableau et les résultats des plans précédents y figurent sous leur nom technique.
4. Attendu : chaque couche dessinée garde au moins son symbole (une couche à symbole unique : son symbole à côté de son nom) ; aucun tableau sans géométrie ; les résultats des plans précédents nommés lisiblement ou repliés, jamais sous un nom technique brut.

## Cause Hypothesis

`fit_legend` (`qgis-plugin/cassini_qgis/layout_export.py`) passe en dernier recours à `collapse_legend`, qui vide l'ordre des nœuds de chaque couche (`setLegendNodeOrder(node, [])`) : la couche reste sous son seul nom, sans symbole. Le filtre de la légende ne retire ni les tableaux sans géométrie ni les résultats hors `focus`.

## Acceptance Criteria

1. **La légende reste lisible sur un projet chargé**
   **Given** un projet de 20 couches ou plus avec un tableau sans géométrie et des résultats de plans précédents
   **When** on exporte un PDF
   **Then** chaque couche dessinée a au moins un symbole dans la légende, aucun tableau sans géométrie n'y figure, et aucun nom technique brut de résultat n'y figure
2. **Tests cover the condition found and fixed**
   **Given** la suite de l'extension et une sonde sous QGIS réel
   **When** elles tournent
   **Then** un test qui échoue sur le défaut et passe sur la correction couvre la légende repliée, un autre le tableau sans géométrie, un autre les résultats précédents
3. **Or: no change is needed, with proof**
   **Given** la reproduction
   **When** elle est jouée sur le code actuel
   **Then** la légende garde déjà ses symboles, preuve consignée en Notes — remplace 1 et 2

## References

- parent — none
- `qgis-plugin/cassini_qgis/layout_export.py` (`fit_legend`, `collapse_legend`, `LEGEND_STEPS`)
- ticket 6.9 (`epic-export-et-demo`), légende en clair

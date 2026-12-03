---
id: 15
type: bug
title: "La légende du PDF affiche « Band 1 (Gray) » sous chaque raster à une bande de l'utilisateur"
parent: none
covers: []
after: [12]
assignee: ""
refined: true
hitl: false
risk: low
severity: P3
---

# La légende du PDF affiche « Band 1 (Gray) » sous chaque raster à une bande de l'utilisateur

## Description

Dans la légende d'un PDF exporté, chaque raster à une bande du projet (MNT, ombrage, notes, masques) porte l'intitulé technique de QGIS « Band 1 (Gray) » sous son nom. Le ticket 6.9 ne retire cet intitulé que pour les rasters d'un plan exporté avec `focus` ; les rasters de l'utilisateur et les résultats des plans précédents le gardent. La légende doit dire le nom de la couche et sa rampe, jamais « Band 1 (Gray) ».

## Reproduction

`qgis-plugin/tests/probe_pdf_charge.py` (projet chargé), export A3 paysage sans `focus` : la légende montre « Band 1 (Gray) » sous le MNT, l'ombrage et les rasters de résultat.

## Cause Hypothesis

`hide_band_label` n'est appliqué que quand `focus.hide_band_labels` est vrai (ticket 6.9).

## Acceptance Criteria

1. **Given** un export sans `focus` d'un projet avec des rasters à une bande, **When** on exporte, **Then** aucun « Band N (…) » n'apparaît dans la légende, et le nom et la rampe restent.
2. **Tests cover the condition found and fixed** — contrôle ajouté à `probe_pdf_charge.py`, test unitaire.
3. **Or: no change is needed, with proof** — remplace 1 et 2.

## References

- ticket 6.9 (`hide_band_label`), bug 10 du backlog (légende)

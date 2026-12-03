---
id: 10
type: bug
title: "La légende du PDF garde des détails illisibles : atlas non filtré par page, raster couleur en carré rouge, rampe à six décimales"
parent: none
covers: []
after: [1]
assignee: ""
refined: true
hitl: false
risk: low
severity: P3
---

# La légende du PDF garde des détails illisibles : atlas non filtré par page, raster couleur en carré rouge, rampe à six décimales

## Description

Trois défauts relevés par la sonde du projet chargé (story 6) : sur chaque page d'un atlas, la légende liste les 25 couches du projet, même celles absentes du cadre ; une image en couleurs (RVB) repliée dans la légende ne montre qu'un carré rouge (sa première bande) ; la rampe d'un MNT écrit ses bornes avec six décimales (« 1 326,349731 »). La légende de l'atlas ne doit citer que ce que la page dessine, une image RVB doit se dire sans symbole trompeur, et les bornes d'une rampe s'écrire arrondies.

## Reproduction

`qgis-plugin/tests/probe_pdf_charge.py` (story 6), QGIS 3.44.15, `QT_QPA_PLATFORM=windows` : pages de l'atlas, export A3 paysage ; PNG à côté des PDF.

## Cause Hypothesis

Le filtre par la carte de la légende n'est pas armé pour l'atlas ; `collapse_legend` prend le premier nœud d'une image RVB (bande rouge) ; les étiquettes de rampe gardent la précision brute du raster.

## Acceptance Criteria

1. **Given** la sonde de la story 6, **When** elle tourne, **Then** la légende de chaque page d'atlas ne cite que les couches dessinées sur la page, une image RVB n'a pas de carré d'une seule bande, et les bornes de rampe sont arrondies.
2. **Tests cover the condition found and fixed** — contrôles ajoutés à la sonde, tests unitaires de l'arrondi.
3. **Or: no change is needed, with proof** — remplace 1 et 2.

## References

- parent — none
- story 6 du backlog (sonde du projet chargé), bug 1 (légende repliée)

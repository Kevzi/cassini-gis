---
id: 13
type: bug
title: "Les couches créées par une demande prennent une symbologie au hasard au lieu d'un style adapté à ce qu'elles montrent"
parent: none
covers: []
after: [12]
assignee: ""
refined: true
hitl: false
risk: medium
severity: P2
---

# Les couches créées par une demande prennent une symbologie au hasard au lieu d'un style adapté à ce qu'elles montrent

## Description

Un résultat de pente s'affiche en gris, un champ de vision en noir et blanc, une sélection dans une couleur tirée au hasard, un décompte par secteur en aplat uniforme. L'utilisateur doit restyler chaque couche à la main pour lire la carte. Chaque type de résultat doit recevoir un style par défaut qui le rend lisible : rampe du vert au rouge pour une pente, visible coloré et masqué transparent pour un champ de vision, mise en évidence (contour épais, couleur vive) pour une sélection, dégradé selon la valeur pour un décompte ou une somme, voile léger pour un tampon ou une zone (bugs 3 et 7).

## Reproduction

Comme le bug 12 ; regarder la carte et un PDF exporté après chaque demande.

## Cause Hypothesis

Les sorties raster gardent le rendu gris par défaut de QGIS et les sorties vecteur un symbole au hasard, sauf le placement et l'allègement des surfaces (bugs 3 et 7) ; `map.graduated_style`, `map.topographic_style` et `layer.set_style` existent mais ne sont pas appliqués par défaut aux résultats.

## Acceptance Criteria

1. **Given** la reproduction, **When** les demandes sont exécutées, **Then** chaque type de résultat a un style lisible par défaut (pente, champ de vision, sélection, décompte ou somme par zone, tampon et zone), sans masquer la carte, et un style donné ensuite par `layer.set_style` l'emporte.
2. **Tests cover the condition found and fixed** — un test par type de résultat, la sonde du projet chargé (`probe_pdf_charge.py`) avec PNG regardé.
3. **Or: no change is needed, with proof** — remplace 1 et 2.

## References

- parent — none
- bugs 3 et 7 (surfaces), `qgis-plugin/cassini_qgis/style_gestures.py`, `map.graduated_style`, `layer.set_style`

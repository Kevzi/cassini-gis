---
id: 4
type: bug
title: "Chaque page de l'atlas PDF est cadrée collée à l'entité et sa barre d'échelle affiche 0"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: low
severity: P2
---

# Chaque page de l'atlas PDF est cadrée collée à l'entité et sa barre d'échelle affiche 0

## Description

Avec `layout.export_atlas` sur une couche de petits polygones, chaque page est cadrée au ras de l'entité : on ne voit qu'un aplat de sa couleur, sans le terrain autour, et la barre d'échelle se réduit à « 0 ». Chaque page doit montrer l'entité avec une marge qui situe le terrain, et une barre d'échelle chiffrée.

## Reproduction

1. QGIS 3.44.15, couche de polygones de quelques hectares sur un fond d'image.
2. `layout.export_atlas` {"title": "Atlas", "coverage_layer_id": <couche>, "label_field": "nom"}.
3. Constaté : page = aplat, barre d'échelle « 0 », légende remplie de couches de session.
4. Attendu : entité centrée avec une marge (par exemple 10 à 20 % de son étendue, et une échelle plancher), barre d'échelle chiffrée.

## Cause Hypothesis

L'atlas cadre sur l'emprise exacte de l'entité (marge nulle, pas d'échelle plancher) dans `layout_export.py` (atlas) ; la barre d'échelle prend une unité inadaptée à l'étendue minuscule.

## Acceptance Criteria

1. **Chaque page situe l'entité**
   **Given** la reproduction
   **When** on exporte l'atlas
   **Then** chaque page montre l'entité avec une marge, et la barre d'échelle est chiffrée
2. **Tests cover the condition found and fixed** — test de la marge et de l'échelle plancher, sonde sous QGIS réel.
3. **Or: no change is needed, with proof** — remplace 1 et 2 si la reproduction ne montre pas le défaut.

## References

- parent — none
- `qgis-plugin/cassini_qgis/layout_export.py` (atlas), ticket 10.15

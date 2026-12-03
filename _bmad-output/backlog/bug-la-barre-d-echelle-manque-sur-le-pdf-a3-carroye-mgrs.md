---
id: 8
type: bug
title: "La barre d'échelle manque sur un PDF A3 paysage carroyé en MGRS"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: low
severity: P2
---

# La barre d'échelle manque sur un PDF A3 paysage carroyé en MGRS

## Description

Un export `layout.export_pdf` en A3 paysage avec un carroyage MGRS de 10 km, sur un projet d'environ 60 km d'emprise et de plus de 20 couches, sort sans barre d'échelle : rien sous la carte, alors que l'export sans carroyage la montre. Chaque PDF doit porter sa barre d'échelle chiffrée.

## Reproduction

1. QGIS 3.44.15, projet en UTM 31N d'environ 60 × 60 km, plus de 20 couches.
2. `layout.export_pdf` {"title": "Carte", "page_size": "a3", "orientation": "landscape", "grid": {"kind": "mgrs", "interval": {"value": 10, "unit": "km"}}}.
3. Constaté : aucune barre d'échelle sur la page ; encart MGRS présent.
4. Attendu : barre d'échelle chiffrée sous la carte, sans chevaucher l'encart ni les étiquettes du carroyage.

## Cause Hypothesis

L'encart du carroyage MGRS ou la légende repliée prend la place de la barre, ou la barre est masquée par un placement qui la sort de la page ; à établir en sonde.

## Acceptance Criteria

1. **Given** la reproduction, **When** on exporte, **Then** la barre d'échelle est visible et chiffrée.
2. **Tests cover the condition found and fixed** — sonde sous QGIS réel avec ce cas.
3. **Or: no change is needed, with proof** — remplace 1 et 2.

## References

- parent — none
- `qgis-plugin/cassini_qgis/layout_export.py` (barre d'échelle, encart MGRS)

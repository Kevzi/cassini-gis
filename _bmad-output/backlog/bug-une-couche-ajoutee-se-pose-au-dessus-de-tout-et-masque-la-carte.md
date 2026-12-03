---
id: 3
type: bug
title: "Une couche de polygones ajoutée se pose au-dessus de tout avec un remplissage opaque qui masque la carte"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: medium
severity: P2
---

# Une couche de polygones ajoutée se pose au-dessus de tout avec un remplissage opaque qui masque la carte

## Description

Après `layer.add` d'un GeoPackage de polygones (des limites de zones), la couche se pose en tête de pile avec le remplissage plein que QGIS lui donne par défaut : sur le PDF qui suit, elle cache l'image, les routes, les points et les étiquettes. Une couche de surfaces ajoutée doit se ranger avec les surfaces (sous les lignes et les points) et ne pas masquer la carte.

## Reproduction

1. QGIS 3.44.15, projet avec une image, des routes, des points étiquetés.
2. `layer.add` {"path": "limites.gpkg"} (polygones couvrant toute l'emprise), puis `layout.export_pdf` {"title": "Limites"}.
3. Constaté : aplat opaque au-dessus de tout, seules les étiquettes de la nouvelle couche restent visibles.
4. Attendu : la couche rangée au-dessus des rasters et des autres surfaces mais sous les lignes et les points ; un style qui laisse voir la carte (contour, ou remplissage transparent).

## Cause Hypothesis

`layer_add.py` ajoute la couche en tête de l'arbre du projet et garde le symbole par défaut de QGIS (remplissage plein, couleur au hasard).

## Acceptance Criteria

1. **La couche ajoutée ne masque pas la carte**
   **Given** la reproduction
   **When** on ajoute la couche puis on exporte
   **Then** elle est rangée avec les surfaces, sous les lignes et les points, et son style laisse voir ce qui est dessous
2. **Tests cover the condition found and fixed** — un test de l'ordre et un test du style, plus la sonde sous QGIS réel.
3. **Or: no change is needed, with proof** — remplace 1 et 2 si la reproduction ne montre pas le défaut.

## References

- parent — none
- `qgis-plugin/cassini_qgis/layer_add.py`, `layer.arrange` (rangement existant)

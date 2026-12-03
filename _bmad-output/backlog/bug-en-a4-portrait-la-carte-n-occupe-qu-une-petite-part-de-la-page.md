---
id: 5
type: bug
title: "En A4 portrait, la carte n'occupe qu'une petite part de la page"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: low
severity: P3
---

# En A4 portrait, la carte n'occupe qu'une petite part de la page

## Description

Avec `page_size: a4` et `orientation: portrait`, la carte d'une emprise à peu près carrée n'occupe qu'environ un tiers de la page : un grand blanc sous la carte, la barre d'échelle tout en bas, la légende à droite qui écrase la carte. La carte doit occuper l'essentiel de la page (légende sous la carte en portrait, par exemple).

## Reproduction

1. QGIS 3.44.15, projet d'emprise à peu près carrée.
2. `layout.export_pdf` {"title": "Carte", "page_size": "a4", "orientation": "portrait"}.
3. Constaté : carte petite, grand espace vide, échelle loin en bas.
4. Attendu : carte sur la plus grande part de la page, légende placée là où il y a de la place, échelle sous la carte.

## Cause Hypothesis

Le gabarit de mise en page (`layout_export.py`) place la légende à droite quelle que soit l'orientation ; en portrait, la largeur restante pour la carte est trop faible.

## Acceptance Criteria

1. **La carte remplit la page**
   **Given** la reproduction
   **When** on exporte
   **Then** la carte occupe la plus grande part de la page, sans grand blanc
2. **Tests cover the condition found and fixed** — test du gabarit en portrait et en paysage, sonde sous QGIS réel.
3. **Or: no change is needed, with proof** — remplace 1 et 2 si la reproduction ne montre pas le défaut.

## References

- parent — none
- `qgis-plugin/cassini_qgis/layout_export.py` (gabarit, `page_size`, `orientation`), ticket 11.x du format de page

---
id: 9
type: bug
title: "La ligne des sources déborde de la page du PDF quand le projet a beaucoup de fichiers"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: low
severity: P3
---

# La ligne des sources déborde de la page du PDF quand le projet a beaucoup de fichiers

## Description

Sur un projet d'une vingtaine de fichiers et quelques résultats, la ligne des sources en bas du PDF passe sur trois lignes et plus, puis sort de la page : la fin est coupée. Les sources doivent tenir sur la page, quitte à être abrégées (« … et N autres ») ou écrites en plus petit.

## Reproduction

1. QGIS 3.44.15, projet de plus de 20 couches issues de fichiers, plus des résultats d'analyse.
2. `layout.export_pdf` {"title": "Carte", "page_size": "a3", "orientation": "landscape"}.
3. Constaté : la ligne des sources sort par le bas de la page.
4. Attendu : sources entièrement sur la page, abrégées au besoin.

## Cause Hypothesis

Le cadre des sources a une hauteur fixe et le texte n'est ni borné ni réduit (`layout_export.py`).

## Acceptance Criteria

1. **Given** la reproduction, **When** on exporte, **Then** les sources tiennent sur la page.
2. **Tests cover the condition found and fixed** — test de l'abréviation, sonde sous QGIS réel.
3. **Or: no change is needed, with proof** — remplace 1 et 2.

## References

- parent — none
- `qgis-plugin/cassini_qgis/layout_export.py` (ligne des sources)

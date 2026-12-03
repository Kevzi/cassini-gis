---
id: 7
type: bug
title: "Un résultat d'analyse d'un plan précédent se dessine opaque au-dessus de tout et masque la carte du PDF"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: medium
severity: P2
---

# Un résultat d'analyse d'un plan précédent se dessine opaque au-dessus de tout et masque la carte du PDF

## Description

Après une session de plusieurs demandes, une couche de polygones produite par un plan précédent (par exemple le décompte de points par secteur, `analysis.count_points_in_polygon`) reste en tête de l'arbre du projet avec un remplissage plein : la carte exportée ensuite par `layout.export_pdf` (un autre plan) n'est qu'un aplat de couleur, l'image, les routes et les points disparaissent dessous. Un résultat de surfaces d'un plan précédent doit se ranger et se dessiner comme une couche de surfaces ajoutée (bug 3) : sous les lignes et les points, en remplissage transparent.

## Reproduction

1. QGIS 3.44.15, projet avec image, routes, points étiquetés et une couche de secteurs (polygones).
2. Plan 1 : `analysis.count_points_in_polygon` {"layer_id": <secteurs>, "points_layer_id": <points>}.
3. Plan 2 : `layout.export_pdf` {"title": "Carte de synthèse", "page_size": "a3", "orientation": "landscape"}.
4. Constaté : le résultat du plan 1 couvre toute la carte d'un aplat opaque.
5. Attendu : le résultat rangé avec les surfaces et dessiné de façon à laisser voir la carte.

## Cause Hypothesis

Les couches de résultat sont ajoutées en tête de l'arbre avec le symbole par défaut de QGIS ; le rangement et l'allègement du bug 3 ne valent que pour `layer.add`, et le `focus` du ticket 6.9 ne concerne que le plan de l'export.

## Acceptance Criteria

1. **Given** la reproduction, **When** on exporte, **Then** le résultat du plan précédent laisse voir l'image, les routes et les points.
2. **Tests cover the condition found and fixed** — un test du rangement et du style des résultats de surfaces, plus une sonde sous QGIS réel.
3. **Or: no change is needed, with proof** — remplace 1 et 2.

## References

- parent — none
- bug 3 du backlog (couche ajoutée), ticket 6.9 (`focus`)

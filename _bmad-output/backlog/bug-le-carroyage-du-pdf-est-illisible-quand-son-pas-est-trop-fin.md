---
id: 2
type: bug
title: "Le carroyage du PDF devient un maillage noir illisible quand son pas est trop fin pour l'emprise"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: medium
severity: P2
---

# Le carroyage du PDF devient un maillage noir illisible quand son pas est trop fin pour l'emprise

## Description

Un carroyage demandé tous les 1 km sur une carte d'environ 60 km de côté trace une soixantaine de lignes et autant d'étiquettes par côté : la carte disparaît sous un maillage noir et les coordonnées se chevauchent. L'export doit rester lisible : soit il signale que le pas est trop fin pour l'échelle et propose un pas plus grand, soit il garde le pas demandé mais n'étiquette qu'une ligne sur N et allège le trait, selon la règle choisie au plan.

## Reproduction

1. QGIS 3.44.15, projet en UTM 31N d'environ 60 × 60 km.
2. `layout.export_pdf` {"title": "Carte", "grid": {"kind": "projected", "epsg": 32631, "interval": {"value": 1, "unit": "km"}}}.
3. Constaté : environ 60 lignes et 60 étiquettes par côté, carte illisible.
4. Attendu : une carte lisible (pas d'étiquettes qui se chevauchent, trait qui ne masque pas la carte), et un avertissement dans le résultat quand le pas est changé ou allégé.

## Cause Hypothesis

Le pas est appliqué tel quel quelle que soit l'échelle de la carte (`layout_export.py`, montage du carroyage) ; aucune borne sur le nombre de lignes par côté.

## Acceptance Criteria

1. **Le carroyage reste lisible**
   **Given** une emprise d'environ 60 km et un pas de 1 km
   **When** on exporte le PDF
   **Then** les étiquettes ne se chevauchent pas, le trait ne masque pas la carte, et le résultat dit ce qui a été adapté
2. **Tests cover the condition found and fixed**
   **Given** la suite de l'extension (calcul du nombre de lignes) et une sonde sous QGIS réel
   **When** elles tournent
   **Then** un test échoue sur le défaut et passe sur la correction, et un autre vérifie qu'un pas raisonnable n'est pas changé
3. **Or: no change is needed, with proof** — remplace 1 et 2 si la reproduction ne montre pas le défaut.

## References

- parent — none
- `qgis-plugin/cassini_qgis/layout_export.py` (carroyage), commande `layout.export_pdf` (`grid`)

## Notes

- Open question: adapter le pas, n'étiqueter qu'une ligne sur N, ou refuser le pas trop fin : à trancher au plan, d'après AD et le catalogue.

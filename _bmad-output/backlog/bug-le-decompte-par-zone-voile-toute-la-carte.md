---
id: 16
type: bug
title: "Le décompte ou la somme par zone voile toute la carte à 70 % d'opacité"
parent: none
covers: []
after: [13]
assignee: ""
refined: true
hitl: false
risk: low
severity: P3
---

# Le décompte ou la somme par zone voile toute la carte à 70 % d'opacité

## Description

Le style par défaut des couches de mesure par zone (bug 13 : décompte, somme, statistiques zonales, surface) est un dégradé à 70 % d'opacité. Quand les zones couvrent toute l'emprise (secteurs, communes), la carte exportée n'est plus qu'un voile jaune : l'image et le fond transparaissent à peine. Les mesures vectorielles par zone doivent laisser voir la carte, comme les tampons (50 %).

## Reproduction

Projet de 60 km avec image satellite et quatre secteurs couvrant toute l'emprise ; décompte de points par secteur, puis export A3 : voile jaune à 70 % sur toute la carte.

## Acceptance Criteria

1. **Given** la reproduction, **When** on exporte, **Then** le dégradé reste lisible et l'image transparaît (opacité des mesures vectorielles par zone à 0,45 ; opacité des rasters de résultat inchangée).
2. **Tests cover the condition found and fixed** — test du noyau sur l'enveloppe, fixture `default-styles.json`, tests de l'extension.

## Notes

- Decision: 0,45, distincte de l'opacité des rasters de résultat (0,7, décision du 2026-11-09) ; constat sur le PDF de l'essai réel de la 0.1.7 (2026-12-03).

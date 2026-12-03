---
id: 12
type: bug
title: "Les couches créées par une demande portent un nom technique (« 15-terrain.slope ») au lieu d'un nom qui dit ce qu'elles montrent"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: medium
severity: P2
---

# Les couches créées par une demande portent un nom technique au lieu d'un nom qui dit ce qu'elles montrent

## Description

Chaque résultat ajouté au projet s'appelle d'après son fichier de sortie : « 15-terrain.slope », « 12-analysis.count_points_in_polygon », « 4-analysis.select_by_attribute ». Dans la liste des couches et dans la légende, l'utilisateur ne sait plus ce que montre chaque couche et doit les renommer à la main. Une couche créée doit porter un nom lisible tiré de la demande : « Pente (%) », « Ponts : classe MLC ≥ 70 », « Routes : largeur ≥ 5,5 m », « Zones à moins de 5 km de <lieu> », « Champ de vision depuis X / Y (6 km) », « Nombre de points par secteur ».

## Reproduction

1. QGIS 3.44.15, projet avec un MNT, un réseau, des points et des secteurs.
2. Demandes : pente en %, sélection des ponts de classe ≥ 70, tampon de 5 km autour d'un lieu, champ de vision depuis un point, décompte par secteur.
3. Constaté : couches nommées « N-commande » dans le panneau des couches et la légende.
4. Attendu : un nom en français qui dit ce que montre la couche, avec les valeurs de la demande ; le fichier sur disque garde son nom technique (AD-10, journal et rejeu inchangés).

## Cause Hypothesis

Le nom de la couche est celui du fichier de sortie que le noyau choisit (AD-10) ; aucun libellé n'est calculé à partir de la commande et de ses paramètres.

## Acceptance Criteria

1. **Given** la reproduction, **When** les demandes sont exécutées, **Then** chaque couche créée porte un nom lisible en français tiré de la commande et de ses paramètres ; deux résultats de même nom sont distingués (numéro d'étape en fin de nom, par exemple).
2. **Tests cover the condition found and fixed** — un test du libellé pour chaque commande qui crée une couche, une sonde sous QGIS réel, rejeu identique.
3. **Or: no change is needed, with proof** — remplace 1 et 2.

## References

- parent — none
- AD-10 (le noyau nomme le fichier de sortie), ticket 6.9 (`focus`, libellé du résultat dans le PDF), bug 1 (« Résultat de l'étape N » dans la légende)

## Notes

- Decision: demande du propriétaire (2026-12-03) : « le nom de la couche créée pour chaque demande n'est pas très intuitif, pareil pour la symbologie ».
- Open question: libellé calculé par le noyau (rendu dans le résultat, posé par l'extension) ou par l'extension ; respecter AD-5 (pas de logique métier dans l'extension) et le rejeu.

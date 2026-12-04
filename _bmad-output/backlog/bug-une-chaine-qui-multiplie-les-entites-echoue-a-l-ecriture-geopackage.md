---
id: 21
type: bug
title: "Une chaîne d'analyse qui multiplie les entités d'un GeoPackage échoue à l'écriture : « UNIQUE constraint failed: fid »"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: high
severity: P1
---

# Une chaîne d'analyse qui multiplie les entités d'un GeoPackage échoue à l'écriture : « UNIQUE constraint failed: fid »

## Description

`network.prepare` échoue dans QGIS sur un réseau routier lu dans un GeoPackage (un export OpenStreetMap, par exemple) : « UNIQUE constraint failed: fid ». La couche d'un GeoPackage porte un champ `fid`. Une étape qui coupe une entité en plusieurs (`native:splitwithlines`, `native:intersection`) donne à chaque morceau le même `fid` dans sa couche temporaire ; l'étape suivante écrit cette couche dans le GeoPackage de sortie, qui prend `fid` pour clé et refuse le doublon. Toute chaîne où une telle étape est suivie d'une autre est touchée : la préparation d'un réseau, et l'intersection suivie du retour au système de la couche. Il faut que ces analyses aboutissent sur une couche GeoPackage.

## Reproduction

Constaté sous QGIS 3.44.15, en Python de QGIS, le 2026-12-04 :

1. Une couche de lignes en EPSG:2154 écrite en GeoPackage (champ `fid` ajouté par le format) : deux lignes qui se croisent.
2. `native:snapgeometries` puis `native:splitwithlines` vers des sorties temporaires : quatre morceaux, `fid` 1, 1, 2, 2.
3. `native:removenullgeometries` vers un `.gpkg` : « Could not write feature into OUTPUT: Feature creation error (OGR error: failed to execute insert : UNIQUE constraint failed: sortie.fid) ».
4. Même échec pour `native:intersection` (couche GeoPackage contre zones GeoPackage, reprojetées vers une sortie temporaire) suivie de `native:reprojectlayer` vers un `.gpkg`.
5. Sans étape après la découpe (découpe écrite directement dans le `.gpkg`), l'écriture réussit ; `native:clip`, `native:union` et `native:explodelines` suivis d'une reprojection réussissent aussi.

## Cause Hypothesis

`ProcessingGesture._advance` (`qgis-plugin/cassini_qgis/analysis.py`) passe la sortie temporaire d'une étape à la suivante telle quelle. Le champ `fid` hérité du GeoPackage y est un attribut ordinaire, dupliqué par la découpe ; l'écrivain GeoPackage de la dernière étape le reprend comme clé.

## Acceptance Criteria

1. **La préparation d'un réseau GeoPackage aboutit**
   **Given** un réseau de lignes qui se croisent, lu dans un GeoPackage
   **When** `network.prepare` tourne sous QGIS
   **Then** la couche préparée est écrite et chargée, avec un tronçon par morceau
2. **L'intersection d'une couche GeoPackage aboutit, retour au système compris**
   **Given** une couche GeoPackage dont une entité coupe deux zones, hors du système de travail
   **When** `analysis.intersect` tourne sous QGIS
   **Then** la couche résultat est écrite et chargée, une entité par morceau
3. **Rien ne change quand les `fid` sont uniques**
   **Given** une chaîne dont aucune étape ne duplique d'entité
   **When** elle tourne
   **Then** ses attributs et son résultat sont ceux d'avant
4. **Les tests couvrent la condition trouvée et corrigée**
   **Given** les tests sans QGIS de l'extension et une sonde sous le vrai QGIS
   **When** ils tournent
   **Then** un test qui échoue sur le défaut et passe avec la correction couvre les critères 1 et 2, et la sonde les rejoue sous QGIS 3.44
5. **Ou : aucun changement n'est nécessaire, avec la preuve**
   **Given** la reproduction
   **When** elle est jouée sur le code actuel
   **Then** l'écriture réussit, avec la preuve dans Notes. Ceci remplace les critères 1 à 4

## Boundaries

- Le noyau, le catalogue, le journal et le rejeu ne changent pas. La correction vit dans l'extension.
- Les fichiers de l'utilisateur ne sont jamais modifiés ; seules les couches temporaires de la chaîne sont touchées.

## References

- parent — none
- geste générique — qgis-plugin/cassini_qgis/analysis.py, `ProcessingGesture._advance`, table `ALGORITHMS` (`network.prepare`, `analysis.intersect`)
- sonde existante — qgis-plugin/tests/probe_prepare.py
- contrat d'architecture — _bmad-output/initiative-cassini-mvp/architecture-noyau-et-facade-qgis/architecture-noyau-et-facade-qgis.md

## Notes

- Decision: 2026-12-04 — point 8 de la liste du propriétaire ; il demande de le régler sans le consulter. Le ticket couvre toute chaîne touchée, pas seulement `network.prepare`, puisque la reproduction montre la même cause sur l'intersection.

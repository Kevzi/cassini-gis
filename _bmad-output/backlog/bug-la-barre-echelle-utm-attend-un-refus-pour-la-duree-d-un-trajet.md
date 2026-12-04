---
id: 20
type: bug
title: "La barre `echelle_utm_reel` attend un refus pour la durée d'un trajet, que `network.shortest_path` calcule"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: low
severity: P3
---

# La barre `echelle_utm_reel` attend un refus pour la durée d'un trajet, que `network.shortest_path` calcule

## Description

La phrase EU36 de la barre de mesure `echelle_utm_reel` (« Donne le temps de trajet en voiture entre le point 451 000 / 5 409 000 et le point 457 000 / 5 401 000, UTM 31N. ») attend un refus `travel_time`. `network.shortest_path` rend pourtant la durée du chemin en secondes, et la couche de routes de la barre est dans son inventaire (EU34 s'en sert). La barre récompense donc un refus faux et punit le bon plan. Il faut que EU36 attende le plan juste.

## Reproduction

1. `ai/tests/echelle_utm_reel/phrases.json`, EU36 : `"kind": "refusal"`, `"missing": ["travel_time"]`.
2. EU34, même barre : `network.shortest_path` sur `routes_09b3d7f2_6c18_4e5b_a0d9_3e41c8f25b67`, mode `car`, points en EPSG:32631.
3. Le catalogue (`network.shortest_path`) : « Rend la longueur du chemin en mètres et sa durée en secondes. »

Constat du bug 19 (relevé dans deferred-work), au commit `bdcf831`.

## Cause Hypothesis

EU36 a été écrite avant `network.shortest_path` ; son mot-clé `travel_time` ne correspond à aucun identifiant, donc le contrôle des refus devenus faux ne l'a pas vue.

## Acceptance Criteria

1. **EU36 attend le plus court chemin**
   **Given** la barre `echelle_utm_reel`
   **When** ses attendus sont lus
   **Then** EU36 attend un `network.shortest_path` sur la couche de routes, mode `car`, départ 451 000 / 5 409 000 et arrivée 457 000 / 5 401 000 en EPSG:32631, et passe les contrôles communs (`common::invalid`)
2. **Les tests sans modèle de la barre restent verts**
   **Given** les tests sans modèle de `ai/tests/echelle_utm_reel.rs`
   **When** ils tournent
   **Then** ils passent ; le test qui casse un refus s'appuie sur un refus encore attendu, et le minimum de refus de la barre suit les deux qui restent (EU33, EU35)

## Boundaries

- Seuil `NEEDED` (33/44) inchangé : décision du propriétaire du 2026-11-11. Le modèle installé, qui refusait EU36, peut y perdre une phrase ; c'est la mesure juste.
- Aucun autre attendu ne change ; aucune phrase n'est ajoutée.

## References

- parent — none
- bug d'origine — _bmad-output/backlog/bug-la-chaine-d-entrainement-contredit-le-catalogue-sur-les-rasters-listes-et-la-duree-d-un-trajet.md
- barre — ai/tests/echelle_utm_reel.rs, ai/tests/echelle_utm_reel/phrases.json
- doc — docs/entrainement-du-modele.md, ligne `echelle_utm_reel` et « Mots-clés des refus »

## Notes

- Decision: 2026-12-04 — le propriétaire demande de régler ce point sans le consulter ; le minimum de refus passe de 3 à 2 plutôt que d'écrire une phrase de refus neuve.

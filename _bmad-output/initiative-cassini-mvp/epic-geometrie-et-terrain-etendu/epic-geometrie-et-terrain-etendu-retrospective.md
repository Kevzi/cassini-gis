---
epic: epic-geometrie-et-terrain-etendu
date: 2026-12-01
verdict: accepted-with-open-items
criteria: declared
headless: true
---

# Rétrospective de l'epic 11 — Géométrie et terrain étendu, catalogue figé

## Epic summary

Rétro faite tardivement (2026-12-01), sans discussion d'équipe, sur la preuve que l'epic a laissée : `tickets.toml`, les plans, la recette du catalogue, la garde de licences. 23 tickets : 22 `done`, **un seul `built`**, 11.22 (complétion du plan par les conversions de points). Ce ticket reste donc ouvert : voir F1.

## Assumptions

- Le propriétaire a demandé d'enchaîner les rétros sans redemander ; l'analyse repose sur l'état actuel du dépôt, pas sur un rejeu ticket par ticket.
- Aucun journal de session.
- Les Done when 3 et 4 (démonstration réelle, ré-entraînement) reposent sur les tickets de démonstration et de ré-entraînement déjà `done`, dont les plans portent leurs mesures ; je ne les ai pas rejoués.

## Findings

| # | Constat | Source |
|---|---|---|
| F1 | 11.22 : tests du noyau et de `cassini-ai` verts, mais la vérification manuelle « sonde QGIS sur Annecy avec le modèle installé » n'est attestée nulle part ; `probe_demo.py` ne contient aucune conversion de point (`grep MGRS` vide) | plan 11.22, section Verification ; `qgis-plugin/tests/probe_demo.py` |
| F2 | La recette confronte le catalogue au registre et passe | `core/tests/catalogue.rs` : 1 test vert (2026-12-01) |
| F3 | `cassini-ai` : 221 tests verts, 14 ignorés (essais réels) | `cargo test -p cassini-ai` |
| F4 | Aucune dépendance GPL ou LGPL : `cargo deny check licenses` OK | `deny.toml` |
| F5 | Un point du ticket 11.22 reste en report : les mesures et la composition de la CLI notent le plan brut, sans complétion ; cela concerne les attendus des essais réels de 11.23 | plan 11.22, Review Triage Log (low, defer) |
| F6 | La question ouverte de l'epic (GeoJSON 2008 en EPSG:2154 ouvert dans QGIS 3.44 et 4.x) n'a de preuve que pour 3.44 (le poste n'a pas de QGIS 4.x) | epic, Notes ; `deferred-work.md` (limite 4.x des commandes déléguées) |

## Behavior verification

Non rejoué pour cette rétro. Le comportement de bout en bout passe par la démonstration 11.14, vue OK le 2026-12-01 (voir l'état de session) ; elle n'exerce pas la complétion par conversion de point (F1).

## Previous-retro follow-through

Aucune rétro précédente pour cet epic.

## Action items

| # | Action | Constats | Propriétaire |
|---|---|---|---|
| A1 | Passer la sonde QGIS d'Annecy sur 11.22 : un plan dont un point est en MGRS ou WGS84 alors que la couche est en Lambert-93, vérifier la conversion ajoutée, l'exécution et le rejeu ; l'ajouter à `probe_demo_chaine.py` ou à une sonde dédiée commitée | F1 | Dev, session courte |
| A2 | À la clôture de A1, passer 11.22 à `done` | F1 | `bmad-ticket` |
| A3 | Noter la complétion dans les attendus des mesures de la CLI au prochain ré-entraînement (fin d'epic 10) | F5 | Dev |

## Acceptance verdict

**Accepté avec points ouverts**, critères déclarés. Done when : n° 1 catalogue approuvé et recette qui échoue à la divergence **tenu** (F2) ; n° 2 commandes testées sans QGIS **tenu** (tickets `done`, F3) ; n° 3 démonstration MGRS, terrain et PDF A3 carroyé dans QGIS **tenu par les tickets de démonstration `done`**, mais sans preuve de la complétion de point (F1) ; n° 4 modèle ré-entraîné **tenu** par le ticket de ré-entraînement `done` ; n° 5 aucune GPL et recette hors ligne verte **tenu** (F4). Un ticket inachevé (11.22, `built`) : le verdict machine strict serait « rejeté » ; je retiens « accepté avec points ouverts » parce que ce ticket est fini côté code et tests et ne lui manque qu'une vérification manuelle, nommée en A1.

## Open questions

1. GeoJSON 2008 en EPSG:2154 sous QGIS 4.x (F6) : à vérifier dès qu'une série 4.x est installée.

## Suivi au 2026-12-01 (soir)

A1 faite : la sonde commitée `qgis-plugin/tests/probe_demo_chaine.py` (point MGRS sur le MNT d'Annecy, converti en WGS84, reprojeté vers le système du MNT, champ de vision cumulé, PDF A3 carroyé UTM 1 km) a été passée avec le vrai modèle installé (`base-24-1`) et le noyau reconstruit le jour même : `VERDICT : OK`, rejeu identique sur 6 étapes, 0 connexion réseau (26 relevés). Le PDF a été rendu avec le Ghostscript de QGIS et regardé : titre, légende, échelle, flèche du nord, grille UTM de 1 km, sources, couche « 1 observateur » visible sur la carte. Ticket 11.22 à `done` ; verdict inchangé (accepté avec points ouverts : GeoJSON 2008 sous QGIS 4.x, F6).

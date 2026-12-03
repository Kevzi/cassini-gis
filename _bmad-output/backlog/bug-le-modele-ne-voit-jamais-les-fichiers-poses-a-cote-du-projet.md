---
id: 11
type: bug
title: "Le modèle ne voit jamais les fichiers posés à côté du projet : « ouvre les limites des cantons » ne peut pas aboutir"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: medium
severity: P2
---

# Le modèle ne voit jamais les fichiers posés à côté du projet : « ouvre les limites des cantons » ne peut pas aboutir

## Description

L'inventaire montré au modèle a toujours `unloaded_files: []` (`core/src/agent_inventory.rs`, « l'extension ne parcourt pas le disque »), alors que 68 % des exemples d'entraînement en montrent une liste. Quand l'utilisateur demande d'ouvrir un fichier posé à côté de son projet sans en écrire le chemin (« ajoute les limites des cantons », « fais le plan de ville avec le fichier des rues »), le modèle invente un chemin ou ouvre une autre couche. Le produit et l'entraînement doivent dire la même chose : soit le modèle voit les fichiers de données du dossier du projet, soit il apprend à demander le fichier quand le chemin n'est pas écrit.

## Reproduction

1. QGIS 3.44.15, projet enregistré dans un dossier qui contient, à côté des couches ouvertes, un sous-dossier avec `limites_cantons.gpkg` non ouvert.
2. Demande : « Ajoute les limites des cantons à la carte. »
3. Constaté : plan `layer.add` sur un chemin inventé ou sur une autre couche (aucun fichier n'est montré au modèle).
4. Attendu : `layer.add` {"path": "<chemin relatif du fichier>"} si le fichier est montré, ou une question qui demande le fichier.

## Cause Hypothesis

`agent_inventory` vide `unloaded_files` par construction et l'extension ne liste aucun fichier ; le générateur (`training/src/inventories.rs`) en montre dans la majorité des exemples (`deferred-work.md`, entrée « Formes d'inventaire jamais vues à l'entraînement »).

## Acceptance Criteria

1. **Given** la reproduction, **When** on fait la demande, **Then** la réponse est `layer.add` du bon chemin relatif (fichier montré) ou une question qui demande le fichier ; jamais un chemin inventé.
2. **Tests cover the condition found and fixed** — tests du noyau et de l'extension (ou du générateur), sonde sous QGIS réel.
3. **Or: no change is needed, with proof** — remplace 1 et 2.

## References

- parent — none
- `core/src/agent_inventory.rs`, `qgis-plugin/cassini_qgis/inventory.py`, `training/src/inventories.rs`
- AD-9 (fichiers désignés par un chemin relatif au projet), AD-14 (aucun accès réseau)
- `_bmad-output/initiative-cassini-mvp/deferred-work.md` (formes d'inventaire jamais vues)

## Notes

- Decision: le propriétaire met ce bug en tête du backlog (2026-12-03).
- Open question: lister les fichiers de données du dossier du projet (bornes : profondeur, extensions des formats lus par `layer.add`, nombre maximal, chemins relatifs, AD-9), ou retirer les listes de fichiers de l'entraînement et apprendre la question ; à trancher au plan d'après les AD, la taille de l'invite (5.49) et le rejeu.

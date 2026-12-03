---
id: 14
type: story
title: "Le plan proposé montre sur combien d'objets porte chaque étape"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: medium
---

# Le plan proposé montre sur combien d'objets porte chaque étape

## Description

Les erreurs du modèle local les plus dangereuses sont plausibles : un tampon posé sur toute une couche (14 objets) au lieu du seul lieu nommé (1 objet) se lit comme un plan juste. Le plan affiché avant exécution doit dire, pour chaque étape, sur quoi elle porte et combien d'objets : « tampon de 5 km sur 1 objet : <valeur du filtre> » contre « tampon de 5 km sur les 14 objets de <couche> ». L'utilisateur voit l'écart sans connaître les commandes.

## Approach

- Pour chaque étape du plan proposé : la couche d'entrée (nom lisible), et le nombre d'objets qu'elle porte — le `feature_count` de l'inventaire pour une couche du projet ; pour une sélection, le nombre d'objets qui répondent au filtre, compté par QGIS avant l'exécution si c'est possible sans rien modifier, sinon « n objets avant le filtre » ; pour un `step:k`, « résultat de l'étape k ».
- Mise en évidence quand une étape porte sur toute une couche de plus d'un objet alors que la demande cite une valeur précise de cette couche (un nom de lieu présent parmi ses valeurs) : avertissement dans le panneau.
- Aucun changement des commandes ni du journal ; le rejeu reste identique.

## Acceptance Criteria

1. **Given** une demande « zones à moins de 5 km de <lieu> » et un plan qui pose le tampon sur toute la couche des emprises, **When** le plan est proposé, **Then** le panneau dit « sur les N objets de <couche> » et avertit que la demande cite <lieu>.
2. **Given** le plan juste (sélection du lieu puis tampon), **Then** le panneau dit « sur 1 objet » et n'avertit pas.
3. **Given** la suite de tests et une sonde sous QGIS réel, **Then** les deux cas sont couverts, et le rejeu d'anciens journaux reste identique.

## References

- parent — none
- `qgis-plugin/cassini_qgis/panel.py` (affichage du plan), `core/src/serve/plans.rs` (`plan.propose`), bug 12 (noms lisibles des couches)

## Notes

- Decision: demande du propriétaire (2026-12-03), à livrer dans la 0.1.7.
- Open question: compte des objets d'une sélection avant exécution (ordre de lecture à QGIS, sans effet sur le projet) ou seulement le compte de la couche d'entrée ; respecter AD-5 et la latence de la proposition.

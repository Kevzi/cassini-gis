---
id: 22
type: bug
title: "Un ancien journal diverge au rejeu parce que l'export PDF rejoué rend un avertissement de mise en page qu'il n'avait pas"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: high
severity: P2
---

# Un ancien journal diverge au rejeu parce que l'export PDF rejoué rend un avertissement de mise en page qu'il n'avait pas

## Description

Le résultat de `layout.export_pdf` porte un champ `warnings` : des conseils sur la lisibilité de la page (résultat non mis en évidence, entrée 7.9 ; carroyage serré, bogue 2 ; gabarit portrait, bogue 5). Depuis les bogues 2 et 5, un export rejoué peut rendre un avertissement que la ligne du journal, écrite avant, ne porte pas. Le rejeu compare tout le résultat et s'arrête sur `replay.diverged`, alors que la carte et le fichier sont les mêmes. Il faut qu'un journal d'avant se rejoue au bout, et qu'une différence d'avertissements reste visible.

## Reproduction

1. Une ligne `layout.export_pdf` réussie écrite avant le bogue 2, sans `warnings`, avec un carroyage dont l'écart sur la page est sous 5 mm.
2. `replay` : le geste rend maintenant `warnings` (carroyage serré). `same_result` (`core/src/journal/summary.rs`) compare tout le résultat ; `LATE_FIELDS` ne contient pas `warnings`.
3. Le rejeu s'arrête : « la commande layout.export_pdf ne redonne pas le même résultat ou la même erreur ».

Constat par lecture du code au commit `3a4ca43` ; écart déjà relevé dans deferred-work (bogues 2 et 5 du backlog, 2026-12-03).

## Cause Hypothesis

`warnings` est comparé comme un résultat. Le mettre dans `LATE_FIELDS` ne suffit pas : absent veut dire « aucun avertissement », et une ligne qui en portait déjà un (7.9) diverge quand même.

## Acceptance Criteria

1. **Un journal d'avant se rejoue au bout**
   **Given** une ligne `layout.export_pdf` sans `warnings`
   **When** le rejeu rend le même résultat plus un avertissement
   **Then** le rejeu continue, et son bilan (`ReplayReport.warnings`) dit l'étape et les avertissements nouveaux
2. **Des avertissements différents ne font pas diverger, mais se voient**
   **Given** une ligne qui porte des avertissements
   **When** le rejeu en rend d'autres, ou aucun
   **Then** le rejeu continue, et son bilan dit l'étape, ce que le journal portait et ce que le rejeu rend
3. **Le reste du résultat se compare comme avant**
   **Given** une ligne dont un autre champ que `warnings` diffère du rejeu
   **When** le rejeu la compare
   **Then** il s'arrête sur `replay.diverged`, comme aujourd'hui
4. **Les tests couvrent la condition trouvée et corrigée**
   **Given** les tests du journal de `cassini-core`
   **When** ils tournent
   **Then** un test qui échoue sur le défaut et passe avec la correction couvre chacun des critères 1 à 3
5. **Ou : aucun changement n'est nécessaire, avec la preuve**
   **Given** la reproduction
   **When** elle est jouée sur le code actuel
   **Then** le rejeu va au bout, avec la preuve dans Notes. Ceci remplace les critères 1 à 4

## Boundaries

- Le format du journal ne change pas ; aucune ligne écrite n'est réécrite.
- Seul `warnings` de premier niveau est concerné ; les autres champs gardent leur règle (`LATE_FIELDS` compris).
- Aucun changement de l'extension.

## References

- parent — none
- comparaison — core/src/journal/summary.rs (`same_result`, `LATE_FIELDS`), core/src/journal/replay.rs (boucle de comparaison, `ReplayReport.warnings`)
- résultat de l'export — core/src/commands/layout_export_pdf.rs (`warnings`)
- contrat d'architecture — _bmad-output/initiative-cassini-mvp/architecture-noyau-et-facade-qgis/architecture-noyau-et-facade-qgis.md, AD-11

## Notes

- Decision: 2026-12-04 — point 9 de la liste du propriétaire, à régler sans le consulter. `warnings` est un conseil de lecture, pas un résultat : il ne fait plus diverger le rejeu, mais toute différence va au bilan du rejeu. Limite admise : une ligne résumée (plus de 200 octets) qui portait des avertissements ne se retrouve que si le rejeu rend les mêmes ; sinon elle diverge comme avant.

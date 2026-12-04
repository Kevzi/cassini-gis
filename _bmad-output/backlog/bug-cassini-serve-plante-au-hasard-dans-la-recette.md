---
id: 17
type: bug
title: "`cassini serve` plante au hasard dans la recette GitHub, sans que le même code échoue à la relance"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: high
severity: P2
---

# `cassini serve` plante au hasard dans la recette GitHub, sans que le même code échoue à la relance

## Description

De temps en temps, un test de bout en bout qui lance `cassini serve` échoue dans la recette GitHub : le processus `serve` se termine en erreur. Relancée sur le même code, la recette repasse au vert. Une recette rouge sans cause bloque une release et fait douter de chaque commit. La recette doit être verte à chaque passage sur un code juste. Et si `serve` plante, le journal doit dire pourquoi.

## Reproduction

1. Recette GitHub `recette.yml`, job « Noyau Rust — fmt, tests, clippy », run `46671312901`, commit `87cb463`, 2026-12-01.
2. `cargo test -p cassini --test end_to_end`, test `agent_models_lists_two_models_and_an_unknown_choice_is_refused`. Le test lance `serve` avec un dossier de deux faux modèles, envoie `session.hello`, `agent.models`, puis `plan.propose` avec un modèle inconnu, et ferme l'entrée.
3. Constaté : `panicked at cli/tests/end_to_end.rs:419:5: serve a échoué`. À cette date, le message ne montrait ni le code de sortie ni la sortie d'erreur.
4. Attendu : `serve` se termine avec le code 0 et rend deux réponses.
5. Le code de `serve`, inchangé, a passé la recette juste après (commits `1b81726`, `1d45416`), ainsi que 120 exécutions locales du test.

La recette tourne sur `ubuntu-24.04` (glibc), en profil debug, et les tests s'y exécutent en parallèle sur une machine partagée. Les 120 exécutions locales n'ont pas été faites dans ces conditions.

## Cause Hypothesis

La cause est inconnue. Deux pistes, à départager avant toute correction :

- Une course à la fin du processus, quand l'entrée se ferme : un fil encore actif (lecture de l'entrée, canal d'IA externe) touche une ressource déjà libérée. Une machine de CI chargée change l'ordre des fils, ce qui expliquerait que l'échec ne se voie qu'en CI.
- Ou bien un conflit entre deux tests lancés en parallèle qui ouvrent chacun un `serve` et se disputent une ressource commune (nom du canal d'IA externe, dossier temporaire).

Aucun modèle n'est chargé dans ce test : les deux modèles sont de faux fichiers de quelques octets, et la suite a échoué en 0,24 s.

## Acceptance Criteria

1. **Un plantage de `serve` dit sa cause dans le journal de la recette**
   **Given** un test de bout en bout qui lance `serve`
   **When** `serve` se termine autrement que par le code 0
   **Then** le journal de la recette montre, en plus du code de sortie et de la sortie d'erreur (déjà livrés par le commit `1d45416`), le signal quand il y en a un, et une trace d'appels du fil qui a planté quand il y en a une
2. **Le plantage est reproduit, ou son absence est mesurée, sur la cible de la CI**
   **Given** les conditions du job `noyau` de la recette (`ubuntu-24.04`, `cargo test` lancé comme en CI)
   **When** les tests de bout en bout qui lancent `serve` sont répétés au moins 500 fois
   **Then** le nombre d'échecs et leur signal sont consignés dans Notes
3. **La recette est verte à chaque passage sur un code juste**
   **Given** la cause trouvée au critère 2
   **When** la recette tourne
   **Then** les mêmes 500 répétitions, dans les mêmes conditions, ne donnent aucun échec, et `serve` garde son comportement : mêmes réponses, même journal, même rejeu
4. **Les tests couvrent la condition trouvée et corrigée**
   **Given** la suite de tests du noyau
   **When** elle tourne
   **Then** un test qui échoue sur le défaut et passe avec la correction couvre la condition trouvée (par exemple une pile de fil trop petite, ou une fin de processus pendant qu'un fil travaille)
5. **Ou : aucun changement n'est nécessaire, avec la preuve**
   **Given** les 500 répétitions du critère 2
   **When** aucune n'échoue
   **Then** le critère 1 est livré seul, Notes consigne les mesures, et le ticket se ferme ; il se rouvre au prochain plantage, avec sa cause dans le journal. Ceci remplace les critères 3 et 4

## References

- parent — none
- journal de la recette — run GitHub `46671312901` (commit `87cb463`), job « Noyau Rust — fmt, tests, clippy »
- report — _bmad-output/initiative-cassini-mvp/deferred-work.md, « Deferred from: recette du 2026-12-01 (v0.1.6) »
- contrat d'architecture — _bmad-output/initiative-cassini-mvp/architecture-noyau-et-facade-qgis/architecture-noyau-et-facade-qgis.md, canal local

## Notes

- Decision: 2026-12-04 — le propriétaire place ce bug en tête de la file de corrections, après les fins de ligne : d'abord le consigner, ensuite le corriger.
- Open question: le signal SIGSEGV vient du rapport du propriétaire. Aucun journal de recette ni aucun fichier du dépôt ne le montre, car le message de 2026-12-01 ne portait pas encore le code de sortie. Il faut le confirmer au critère 2, ou par le prochain échec.
- Decision: 2026-12-04 — risque `high`, parce que la correction touche au canal local, entrée à risque élevé selon CLAUDE.md §8. La relecture se fait donc à plusieurs lentilles (`thorough`), et la recette GitHub verte sur trois passages successifs sert de contrôle extérieur au ticket.
- Decision: 2026-12-04 — 500 répétitions, choisies par le propriétaire. Ce nombre ne repose sur aucune mesure : un échec a été vu sur environ trois recettes ce jour-là, et aucun en 120 exécutions locales.
- Decision: 2026-12-04 — la piste d'une pile trop petite sous musl est écartée : le job `noyau` tourne en glibc, et la mention de musl dans le journal vient de l'action `cargo-deny`, qui tourne dans son propre conteneur.
- Decision: 2026-12-04 — sévérité P2, parce qu'une relance de la recette contourne le problème.

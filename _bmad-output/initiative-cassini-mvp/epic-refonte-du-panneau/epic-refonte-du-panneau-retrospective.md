---
epic: epic-refonte-du-panneau
date: 2026-12-01
verdict: accepted-with-open-items
criteria: declared
headless: true
---

# Rétrospective de l'epic 12 — Refonte du panneau : le fil de la demande

## Epic summary

Rétro faite tardivement (2026-12-01), sans discussion d'équipe, sur la preuve laissée : plans, extension, tests, captures citées dans les plans. Trois tickets, tous `built`, aucun inachevé : 12.1 le fil et ses cartes, 12.2 guidage (« À vous », repère d'avancement, Reformuler), 12.3 rejeu du journal et mode expert.

## Assumptions

- Le propriétaire a demandé d'enchaîner les rétros sans redemander ; l'analyse porte sur l'état actuel du dépôt, pas sur un rejeu des diffs.
- Les captures citées (`%TEMP%\capture-panneau\`) ne sont plus relues ici : seules les mentions des plans font foi.
- Aucun journal de session.

## Findings

| # | Constat | Source |
|---|---|---|
| F1 | Les tests de l'extension passent (1 207, 2026-12-01) et la garde de l'extension est propre | `python -I -m unittest discover -s qgis-plugin/tests` ; `check_extension.py` |
| F2 | 12.1 : captures du vrai panneau à 340 px refaites et regardées, six états en thème clair ; en thème sombre seulement le plan proposé et le résultat | plan 12.1, tâche `capture.py` étendu (l. 69) |
| F3 | 12.2 : captures à 340 px des étapes guidées ; un défaut de 12.1 (lignes d'étape coupées, état « En atte ») relevé et corrigé pendant 12.2 | plan 12.2 l. 77-78 |
| F4 | 12.3 : la ligne du Journal de session porte le libellé court au lieu de l'identifiant ; le rejeu passe par l'appel du noyau existant, sans logique métier dans l'extension | plan 12.3 l. 77 ; epic, Boundaries |
| F5 | Le thème sombre repose sur des couleurs approchées de la maquette (inconnue de l'epic : à relever sur un QGIS « Night Mapping ») ; rien dans les plans ne dit qu'elle a été levée | epic, Notes (Unknown) |

## Behavior verification

Non rejoué ici : le panneau n'a pas été rouvert dans QGIS pour cette rétro. Les sondes de bout en bout de l'extension (`probe_end_to_end`, démo 11.14) qui passent à travers ce panneau ont été vues OK le 2026-12-01 (état de la session précédente).

## Previous-retro follow-through

Aucune rétro précédente pour cet epic.

## Action items

| # | Action | Constats | Propriétaire |
|---|---|---|---|
| A1 | Captures des quatre états manquants en thème sombre (repos, composition, exécution, erreur d'étape), à 340 px, et relevé des couleurs sur « Night Mapping » | F2, F5 | Dev, session courte, avant la publication |
| A2 | Passer 12.1 à 12.3 à `done` | — | Fait le 2026-12-01 |

## Acceptance verdict

**Accepté avec points ouverts**, critères déclarés. Done when : n° 1 (six états, clair et sombre, 340 px) **tenu en clair, partiel en sombre** (F2) ; n° 2 (demande visible, « À vous », repère, Reformuler) **tenu** (F3) ; n° 3 (rejeu depuis le repli, dit si identique) **tenu** (F4) ; n° 4 (tests et garde, pas de logique métier) **tenu** (F1, F4). Point ouvert : le thème sombre sur quatre états.

## Open questions

1. Le thème sombre approché suffit-il pour la publication, ou faut-il le relever sur un vrai QGIS sombre avant la vidéo de démonstration ?

## Suivi au 2026-12-01 (nuit)

A1 faite : l'outil de capture jeté de l'epic (`%TEMP%\capture-panneau\capture.py`) est remplacé par une sonde commitée, `qgis-plugin/tests/probe_panel_sombre.py` : le vrai panneau, 340 px, piloté par les événements du noyau, catalogue du vrai noyau, palette sombre (style Fusion) puis clair. Les six états ont été capturés en sombre et regardés : repos, composition, plan proposé, exécution, résultat, erreur d'étape. Texte lisible, rien de coupé, boutons secondaires et repères « À vous » corrects ; la première version de la sonde montrait des zones claires sur fond sombre, par la faute du style Windows natif qui ignore la palette (corrigé dans la sonde, pas dans le panneau).

Limites, à ne pas lire comme une preuve plus large : la palette est celle de Fusion foncé, pas celle d'un vrai QGIS « Night Mapping » (le point inconnu F5 reste ouvert) ; dans l'état « exécution », la sonde n'envoie que l'événement `plan_step` sans passer par l'approbation, donc « Valider le plan » et « Refuser » restent affichés, ce que le vrai panneau ne ferait pas après un « Valider ». Verdict inchangé.

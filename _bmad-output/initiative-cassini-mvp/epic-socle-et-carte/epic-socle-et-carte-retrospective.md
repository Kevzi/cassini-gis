---
epic: epic-socle-et-carte
date: 2026-12-01
verdict: accepted-with-open-items
criteria: declared
headless: true
---

# Rétrospective de l'epic 1 — Socle technique, verrou hors ligne et recette

## Epic summary

Rétro faite tardivement (2026-12-01), sans discussion d'équipe, sur la preuve que l'epic a laissée : `tickets.toml`, les plans, le dépôt et la recette distante. Onze tickets : 1.1 `done` ; 1.2 à 1.11 `built`. Aucun ticket inachevé. L'epic n'a pas eu de rétro avant celle-ci.

## Assumptions

- Le propriétaire a demandé d'enchaîner les rétros restantes sans redemander ; l'analyse porte sur l'état actuel du dépôt, pas sur un rejeu des diffs ticket par ticket.
- Aucun journal de session pour cet epic : pas de leçon de processus tirée de ce qui a été essayé puis abandonné.

## Findings

| # | Constat | Source |
|---|---|---|
| F1 | La recette tourne à chaque poussée et pull request, et le dernier run est vert (2026-12-01, `3ac1b2f`) ; les deux précédents aussi | `.github/workflows/recette.yml` l. 11-13 ; `gh run list` |
| F2 | La garde hors ligne existe sur le binaire (table d'imports sous Windows) et sur l'interface (`check-offline.mjs`, `verify-basemap.mjs`) | `recette.yml` l. 78, 99 ; `app/scripts/` |
| F3 | Licences : `cargo-deny` tient la liste des licences autorisées (garde AD-14) | `deny.toml`, `recette.yml` l. 7 |
| F4 | Le README porte des schémas Mermaid (3) et a été remis au plan du 14 octobre puis au contrat d'architecture (1.9, 1.10) | `README.md` ; plans 1.9, 1.10 |
| F5 | Le Done when n° 1 (application lancée sous Windows, fond lu dans `/fixtures`) vise une application que le virage du 2026-10-14 a reportée en V2 ; son code reste au dépôt et la recette le compile, mais le produit du MVP est l'extension QGIS | `CLAUDE.md` §3 « Reporté en V2 » ; `change-facade-qgis-avant-app-autonome` |
| F6 | Un workflow `release.yml` de 37 Ko et `deposer-porte-2.yml` ont grandi à côté de la recette : hors périmètre de l'epic, couverts par l'epic publication | `.github/workflows/` |

## Behavior verification

Pas de comportement d'exécution changé par cette rétro. Observé : la recette distante est verte sur le dernier commit poussé (`gh run list`, 2026-12-01).

## Previous-retro follow-through

Aucune rétro précédente (c'est la première epic).

## Action items

| # | Action | Constats | Propriétaire |
|---|---|---|---|
| A1 | Aucune correction de code. Réinterpréter le Done when n° 1 : « l'application autonome compile et s'ouvre » reste vrai pour le code conservé en V2, sans être un critère du MVP | F5 | Fait par cette rétro |
| A2 | Passer 1.2 à 1.11 à `done` | — | Fait le 2026-12-01 |

## Acceptance verdict

**Accepté avec points ouverts**, critères déclarés. Done when : n° 2 (recette verte à chaque poussée, échec si une adresse réseau apparaît dans le style) **tenu** (F1, F2) ; n° 3 (README avec schémas) **tenu** (F4) ; n° 4 (licences écrites, aucune GPL ou LGPL) **tenu** par `cargo-deny` (F3) ; n° 1 **tenu pour le code conservé** mais plus un critère du MVP (F5). Point ouvert unique : l'application autonome n'est plus exercée à la main depuis le virage.

## Open questions

1. L'application autonome (V2) doit-elle être relancée à la main avant la publication, pour s'assurer qu'elle compile encore sur un poste réel ? La recette la compile, elle ne l'ouvre pas.

---
epic: epic-export-et-demo
date: 2026-12-01
verdict: accepted-with-open-items
criteria: declared
headless: true
---

# Rétrospective de l'epic 6 — Scénario de démo de bout en bout

## Epic summary

Rétro faite tardivement (2026-12-01), sans discussion d'équipe. Neuf tickets : 6.1, 6.4, 6.5, 6.6 et 6.9 `done` ; 6.2 et 6.3 `dropped` (absorbés par 6.1) ; 6.7 (refactor sweep) et 6.8 (suite de démo complète en une commande) `built`, passés à `done` par cette rétro. `tickets.py` signale un plan sans ticket, `story-la-sonde-de-demo-juge-la-phrase-de-demo-sur-des-fixtures-syn-plan.md` (`ticket: ''`) : version antérieure de 6.1, laissée en l'état (statut `done`, sans effet sur les comptes).

## Assumptions

- Le propriétaire a demandé d'enchaîner les rétros sans redemander ; analyse sur l'état actuel du dépôt.
- Aucun journal de session.

## Findings

| # | Constat | Source |
|---|---|---|
| F1 | Comportement vérifié **aujourd'hui, avec le noyau reconstruit après les découpages de `journal/mod.rs` et `registry.rs`** : `probe_demo.py` sur les fixtures rend `VERDICT : OK`. D1 phrase de démo hors ligne OK (0 connexion externe sur 31 relevés) ; D2 rejeu identique (9 étapes, `identical: true`) ; D3 PDF titre, légende, échelle, nord, sources OK ; D4 commande de terrain du noyau OK (`terrain.slope`) | exécution du 2026-12-01, noyau `C:\ct-5-57g\release\cassini.exe`, modèle installé |
| F2 | Le plan du refactor sweep 6.7 liste ses vérifications : tests de l'extension et sonde de démo sur les fixtures ; la sonde passe (F1) | plan 6.7, Verification |
| F3 | 6.8 offre la suite en une commande : `qgis-plugin/tests/lancer_demo.ps1`, attendu `RESULTAT GLOBAL : OK` ; ce script n'a pas été lancé tel quel pour cette rétro (la sonde qu'il enveloppe l'a été) | plan 6.8, Verification |
| F4 | La vérification manuelle « ouvrir le PDF du projet réel et le regarder » de 6.8 n'a pas été refaite ici ; le PDF de la démo sur fixtures a été regardé à la session précédente (état 2026-12-01 en mémoire de projet) | plan 6.8 ; mémoire de projet |
| F5 | Un plan orphelin (`ticket: ''`) rend `status` verbeux : à rattacher à 6.1 ou à supprimer | `tickets.py status epic-export-et-demo`, `problems` |

## Behavior verification

Faite (F1) : démo complète sur fixtures, noyau reconstruit à jour, modèle installé, aucune connexion réseau. Non refaits : `lancer_demo.ps1` (F3) et la démo sur les données réelles d'Annecy.

## Previous-retro follow-through

Aucune rétro précédente pour cet epic.

## Action items

| # | Action | Constats | Propriétaire |
|---|---|---|---|
| A1 | Lancer une fois `lancer_demo.ps1` et regarder le PDF du projet réel avant la vidéo de publication | F3, F4 | Propriétaire ou Dev |
| A2 | Rattacher le plan orphelin à 6.1 (`ticket: '1'`) ou l'archiver, pour que `status` n'émette plus de `problems` | F5 | Dev, trivial |
| A3 | Passer 6.7 et 6.8 à `done` | — | Fait le 2026-12-01 |

## Acceptance verdict

**Accepté avec points ouverts**, critères déclarés. Done when : n° 1 phrase de démo de bout en bout hors ligne **tenu** (F1 D1) ; n° 2 rejeu identique **tenu** (F1 D2) ; n° 3 PDF avec titre, légende, échelle, nord, sources **tenu** (F1 D3) ; n° 4 commande de terrain du noyau **tenu** (F1 D4) ; n° 5 scénario sous forme de suite exécutable **tenu** (sonde et `lancer_demo.ps1`, ce dernier non relancé, F3). Aucun ticket inachevé après A3.

## Open questions

1. La démo sur les données réelles d'Annecy (6.6, `done`) doit-elle être rejouée juste avant la vidéo, avec le modèle installé à ce moment-là (`base-24-1`) ? Le propriétaire est le seul à avoir les données.

## Suivi au 2026-12-01 (nuit)

A1 faite : `lancer_demo.ps1` lancé tel quel avec le noyau reconstruit : **`RESULTAT GLOBAL : OK`**, code 0 (fixtures : rejeu identique sur 9 étapes ; projet réel d'Annecy : 10 étapes, D1 à D4 OK). PDF du projet réel rendu avec le Ghostscript de QGIS et regardé : titre, légende avec la couche de pente (0° à 87,8°), flèche du nord, échelle, sources.

Un défaut de la sonde a été trouvé et corrigé en chemin : avec un projet donné en argument, `probe_demo.py` écrivait son journal à côté du **vrai** projet (66 lignes accumulées au fil des essais) et le rejeu rejouait des étapes de projets anciens, d'où une divergence à l'étape 5 (`layout.export_pdf`), identique avec le noyau d'avant les découpages du jour : elle n'avait donc rien à voir avec eux. La sonde travaille désormais sur une copie `<projet>-demo-<date>.qgz` posée à côté, comme `probe_demo_chaine.py`. Reste à la main : les copies et dossiers `*-demo-*.cassini` accumulés hors dépôt, dans `donnees-test-cassini/annecy`, sont à supprimer par le propriétaire quand il le souhaite.

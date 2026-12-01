---
title: 'Découper journal/mod.rs et registry.rs'
type: 'refactor'
ticket: '21'
created: '2026-12-01'
status: 'built'
baseline_revision: '95369a4'
route: 'full'
route_source: 'auto'
risk: 'high'
---

Fait le 2026-12-01, deux commits. `journal/mod.rs` : 2 369 → 1 170 lignes, avec `chain.rs` (chaîne d'empreintes, 108), `history.rs` (historique et plans, 367) et `replay.rs` (rejeu, 777). `registry.rs` : 1 248 → 861 lignes, avec `registry/spec.rs` (RunsIn, AttributeFilter, CommandSpec, trait Command, 411). Chemins publics inchangés (réexports).

Contrôle `thorough` fait à la main faute de relecteur indépendant : comparaison des lignes avant/après (registry : aucune ligne perdue, 4 ajoutées, les déclarations de module ; journal : seules des signatures changent, de visibilité ou de mise en forme), clippy propre, 1 248 tests identiques (core et cli).

Reste, hors de ce ticket : `journal/mod.rs` garde `Session` (environ 900 lignes) et `registry.rs` garde ses erreurs et le programme noyau ; `serve.rs` reste à 1 200 lignes. À reporter au prochain balayage.

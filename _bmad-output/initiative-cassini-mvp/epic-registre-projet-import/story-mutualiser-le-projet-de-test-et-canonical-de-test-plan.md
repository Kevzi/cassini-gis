---
title: 'Mutualiser le projet de test et canonical de test'
type: 'refactor'
ticket: '19'
created: '2026-12-01'
status: 'built'
baseline_revision: '90ad6e7'
route: 'full'
route_source: 'auto'
risk: 'low'
---

Fait le 2026-12-01. `cli/tests/support/projet.rs` porte `temp_dir` et `project_in`, utilisés par `end_to_end.rs`, `mcp.rs` et `parity.rs` ; `parity.rs` emploie `cassini_core::journal::canonical` au lieu de la recoder.

Reste volontairement à part : les copies des tests unitaires de `core` (`journal/tests.rs`, `serve/tests.rs`) et de `cli/src/lib.rs`, car un module de test ne se partage pas entre crates sans exposer du code de test dans le noyau.

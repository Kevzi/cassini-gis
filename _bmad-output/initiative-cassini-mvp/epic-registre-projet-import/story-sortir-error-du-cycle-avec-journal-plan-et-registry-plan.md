---
title: 'Sortir error du cycle avec journal, plan et registry'
type: 'refactor'
ticket: '20'
created: '2026-12-01'
status: 'built'
baseline_revision: '3712229'
route: 'full'
route_source: 'auto'
risk: 'medium'
---

Fait le 2026-12-01. `core/src/error.rs` ne dépend plus de rien : les conversions `From<RegistryError>`, `From<PlanError>` et `From<JournalError>` pour `ErrorReport` vivent maintenant à côté de chacun de ces types (`registry.rs`, `plan.rs`, `journal/mod.rs`). Le cycle `error` ↔ `journal` est rompu ; les conversions et les tests sont inchangés.

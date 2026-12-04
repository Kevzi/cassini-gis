---
title: "EU36 attend le plus court chemin, plus un refus de durée"
type: 'bugfix'
ticket: '20'
created: '2026-12-04'
status: 'built'
baseline_revision: 'bdcf831c76977a9d16842ab8370ee3c909db81e0'
route: 'oneshot'
route_source: 'auto'
risk: 'low'
review: 'quick'
review_source: 'pinned'
lenses_ran: ['quick']
review_loop_iteration: 0
context: []
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** EU36 attend un refus pour la durée d'un trajet, que `network.shortest_path` calcule sur la couche de routes de la barre.

**Approach:** EU36 attend le plan `network.shortest_path` (routes de EU34, `car`, points en EPSG:32631) ; le test du refus cassé passe sur EU35 ; le minimum de refus passe à 2 ; la doc et le commentaire de tête suivent.

</frozen-after-approval>

## Implementation Notes

Petit changement de données de test et de doc (moins de 40 lignes) : route oneshot.

## Verification

**Commands:**
- `cargo test -p cassini-ai --test echelle_utm_reel --locked` -- expected : vert.

## Review Triage Log

Relecture `quick`, 2026-12-04. Verdicts : 3 low, 0 false.

- low, patch — la puce `echelle_utm_reel` de la doc présentait encore le temps de trajet comme un refus : EU36 y est un plan.
- low, patch — la cellule « Refus attendus » de la doc comptait encore 3 refus : 2, nommés, et les deux devenus plans.
- low, patch — le commentaire de tête disait que les deux refus deviennent rouges par leur mot-clé ; seul EU35 (`missing`) l'est, EU33 porte `missing_params` : reformulé.

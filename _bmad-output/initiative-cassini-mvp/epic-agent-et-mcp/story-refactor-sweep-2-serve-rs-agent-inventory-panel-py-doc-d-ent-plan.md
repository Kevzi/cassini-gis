---
title: 'Refactor sweep 2 : serve.rs, agent_inventory, panel.py, doc d entrainement'
type: 'refactor'
ticket: '63'
created: '2026-11-29'
status: 'built'
baseline_revision: 'e2caf9885f4c93779e27fb7a27247d4f6d619b93'
route: 'full'
route_source: 'auto'
risk: 'medium'
review: 'quick'
review_source: 'pinned'
lenses_ran: ['quick']
review_loop_iteration: 0
context: ['{project-root}/_bmad-output/initiative-cassini-mvp/epic-agent-et-mcp/epic-agent-et-mcp-retrospective.md']
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Les tickets 5.33 à 5.62 n'ont eu aucun balayage : `core/src/serve.rs` fait 5 038 lignes (dont 3 846 de tests), `core/src/agent_inventory.rs` et `agent_inventory/sorted_view.rs` 1 744 et 1 597 lignes (tests majoritaires), `qgis-plugin/cassini_qgis/panel.py` 2 352 lignes (`_build` en 455 lignes), et `docs/entrainement-du-modele.md` 3 476 lignes sans section « état courant » (retro agent-et-mcp, F1, F2, F11).

**Approach:** Refactor pur en quatre lots, un commit par lot, tests verts entre les lots : sortir les tests de `serve.rs` et d'`agent_inventory` en fichiers de test séparés, mettre l'état courant du modèle en tête du document d'entraînement et ranger le journal à part, sortir de `panel.py` les widgets et helpers et découper `_build`.

## Boundaries & Constraints

**Always:** Aucun changement de comportement ni de sortie : mêmes noms publics, mêmes chemins `cassini_core::...`, même surface de `CassiniPanel` pour `plugin.py`. `cargo fmt`, `cargo clippy` sans avertissement, extension sous `check_extension.py` (Qt par `qgis.PyQt`, pas d'`except` silencieux). Le noyau reste sans GPL/LGPL et sans réseau. Le fichier `docs/entrainement-du-modele.md` garde son nom (une centaine de renvois sans ancre). L'état courant du modèle se lit à la source (installation, manifeste, plans 5.58 à 5.62), jamais de mémoire.

**Décisions (2026-11-29, tranchées au mieux du projet) :** (1) la partie production de `serve.rs` (1 192 lignes) reste dans le fichier : sa taille est justifiée dans les notes, la découpe de `Channel` et de l'annulation est reportée (état partagé `State`, `Link`) ; (2) dans `panel.py`, seuls les widgets et helpers sortent dans un module à part et `_build` se coupe en sous-méthodes ; la découpe en mixins ou en fonctions de rendu est reportée, faute de QGIS en recette automatique ; (3) pas de nouvelle dépendance ; (4) le journal des nuits va dans `docs/entrainement-du-modele-journal.md`.

**Never:** Pas de ré-entraînement, pas de modèle, pas de changement de génération du jeu d'exemples. Ne pas toucher à `training/` (déjà balayé), au protocole ni au catalogue. Ne pas réécrire le contenu du journal, seulement le déplacer. Ne pas rendre public ce qui est privé quand un module de test enfant suffit. Rien sur le module défense.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Tests déplacés | `cargo test -p cassini-core` avant et après | mêmes noms de tests (au chemin de module près), mêmes nombres, tous verts | un test qui ne compile plus : arrêt, pas de visibilité élargie sans raison |
| Panneau | `plugin.py` appelle `set_banner`, `set_ready`, `on_event`, `set_install_info`, `lang`, `project_file` | surface inchangée, sonde QGIS verte | — |
| Document | renvois vers `entrainement-du-modele.md` | le fichier garde son nom, l'état courant est en tête, le journal est à part avec renvoi | une section déplacée sans renvoi : constat |

</frozen-after-approval>

## Code Map

- `core/src/serve.rs` -- production l. 1-1192 ; `mod tests` l. 1194-5038 (104 tests) avec harnais commun (helpers l. 1200-1246, `Client` l. 2185-2383, commandes factices l. 1825-2182). À sortir en `core/src/serve/tests.rs` (ou `serve/tests/*.rs` par thème : session et rejeu, canal et ordres, `journal.replay`, plans et démos, styles et pentes). Modèle : `journal/tests.rs`.
- `core/src/serve/{calls,external,plans}.rs` -- sous-modules existants, petits blocs de tests ; ne pas déplacer ; ils lisent `super::State`, `Link`, `Msg`, `Source`.
- `core/src/agent_inventory.rs` (768 de production, tests l. 770-1744, 35) et `agent_inventory/sorted_view.rs` (542, tests l. 544-1597, 26) -- tests à sortir en `agent_inventory/tests.rs` et `sorted_view/tests.rs`. Facultatif : `short_ids.rs`, `normalize.rs`.
- `qgis-plugin/cassini_qgis/panel.py` -- widgets `LayerCombo`, `FieldCombo`, `FieldList`, `RequestEdit` (l. 53-168), helpers (l. 193-268), `_StepRow`, `_Fold` ; `_build` l. 501-955. Nouveau module `widgets.py` ; `panel.py` réexporte les noms.
- `qgis-plugin/tests/{test_panel_logic,test_thread,test_external,test_tracer}.py`, `probe_*.py` (QGIS) -- couverture du panneau ; `check_extension.py` ne dépend d'aucun nom de fichier.
- `docs/entrainement-du-modele.md` -- tâches l. 10-1651, mesures l. 1652-2873, séances continues et nuits l. 2874-3476 ; aucune ancre citée dans le dépôt. Journal vers `docs/entrainement-du-modele-journal.md`.
- `_bmad-output/initiative-cassini-mvp/deferred-work.md` -- entrée du bandeau `refused` (`panel.py:183`), à traiter ou re-reporter avec la ligne mise à jour.

## Tasks & Acceptance

**Execution:**
- [ ] `core/src/serve.rs`, `core/src/serve/tests.rs` -- déplacer `mod tests` et son harnais, visibilité minimale -- lot 1
- [ ] `core/src/agent_inventory.rs`, `agent_inventory/sorted_view.rs` et leurs fichiers de tests -- sortir les tests -- lot 2
- [ ] `docs/entrainement-du-modele.md`, `docs/entrainement-du-modele-journal.md`, `docs/README.md`, `README.md` -- section « État courant » en tête, journal déplacé avec renvois -- lot 3
- [ ] `qgis-plugin/cassini_qgis/widgets.py`, `panel.py` -- widgets et helpers en module, `_build` en sous-méthodes -- lot 4
- [ ] `_bmad-output/initiative-cassini-mvp/deferred-work.md` -- constats reportés traités ou re-reportés avec raison ; tailles justifiées dans les notes

**Acceptance Criteria:**
- Given les lots 1 et 2, when `cargo test --release -p cassini-core` tourne, then les mêmes tests passent qu'avant et `serve.rs` ne contient plus de `mod tests` en ligne.
- Given le lot 3, when on ouvre `docs/entrainement-du-modele.md`, then l'état courant du modèle installé se lit avant tout journal, et chaque section déplacée est retrouvable par un renvoi.
- Given le lot 4, when `check_extension.py` et les tests de l'extension tournent puis la sonde QGIS, then tout est vert et `plugin.py` n'a pas changé.

## Implementation Notes

## Plan Change Log

## Review Triage Log

Passe 1 (quick) : 1 high, 4 medium, 2 low, 1 false. Ajout hors relecture : trois tests de `training/src/lib.rs` lisaient la doc déplacée (échec trouvé par `cargo test` du workspace).

| Constat | Verdict | Route | Preuve / action |
|---|---|---|---|
| Trois tests `the_session_command_of_the_doc_*` échouaient : la commande de séance est dans le journal déplacé | high | patch | `include_str!` pointe vers `docs/entrainement-du-modele-journal.md`, workspace vert (45 suites) |
| Chemin `%LOCALAPPDATA%\Cassiniin\models` écrit avec un caractère 0x08 | medium | patch | corrigé au niveau des octets, aucun 0x08 restant |
| État courant : « relevé à la source, pas de mémoire » faux pour les chiffres de reculs et le motif | medium | patch | phrase réécrite : fichiers hors dépôt dits non vérifiables, notes du propriétaire nommées |
| Renvoi « Ajustement continu plus bas » vers une section déplacée | medium | patch | renvoi vers le journal |
| `couverture-phrases-reelles.md:71` pointe une section déplacée | medium | patch | renvoi vers le journal |
| Trois « plus haut » du journal visent l'autre fichier | low | patch | titres du document principal nommés |
| Lignes vides en trop dans `panel.py` | low | patch | réduites à deux |
| Index des sections déplacées doublé en bas du document | false | rejeté | voulu par le plan, c'est le renvoi exigé |
| État courant : faits invérifiables par un relecteur | medium | défaut accepté | dit dans la section ; la preuve reste la machine du propriétaire |


## Design Notes

Pour les tests de `serve.rs`, `#[cfg(test)] mod tests;` dans `serve.rs` et un fichier enfant qui fait `use super::*;` évite tout élargissement de visibilité : un module enfant lit les éléments privés de son parent.

## Verification

**Commands:**
- `cargo test --release --workspace --features cassini/gpu` (environnement de build de `reference-outils-locaux-gpu-et-sonde`) -- expected: tout vert, mêmes nombres de tests
- `cargo fmt --all --check` et `cargo clippy --release --workspace --all-targets` -- expected: sans avertissement
- `python -I qgis-plugin/tests/check_extension.py` et `python -I -m unittest discover -s qgis-plugin/tests` -- expected: succès

**Manual checks (if no CLI):**
- Sonde QGIS du panneau (`probe_program_trust.py`, `probe_demo.py`) après déploiement de l'extension : verdict OK et rendu du panneau inchangé.

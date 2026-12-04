---
title: "Le rejeu ne compare plus les avertissements de mise en page et les rapporte dans son bilan"
type: 'bugfix'
ticket: '22'
created: '2026-12-04'
status: 'built'
baseline_revision: 'e3d88f60c3733a4e8ed104ee7204f93717589186'
route: 'full'
route_source: 'auto'
risk: 'high'
review: 'thorough'
review_source: 'pinned'
lenses_ran: ['blind-hunter', 'edge-case-hunter', 'verification-gap', 'intent-alignment']
review_loop_iteration: 0
context: []
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Un `layout.export_pdf` rejoué peut rendre dans `warnings` un avertissement de lisibilité que sa ligne de journal, écrite avant, ne porte pas, ou d'autres que les siens ; le rejeu compare tout le résultat et s'arrête sur `replay.diverged` alors que la carte est la même.

**Approach:** La comparaison du rejeu ignore le champ `warnings` de premier niveau des deux côtés : d'abord la comparaison actuelle, puis, si elle échoue, la même sans `warnings` dans le résultat rejoué (et sans lui dans la ligne gardée quand elle est en clair). Quand le rejeu passe ainsi et que les avertissements diffèrent, une phrase va dans `ReplayReport.warnings` : l'étape, ce que portait le journal, ce que rend le rejeu.

## Boundaries & Constraints

**Always:** les autres champs se comparent comme avant (`LATE_FIELDS`, résumés, radicaux du bogue 12). Le format du journal ne change pas. Phrases du bilan en français, comme les avertissements existants du rejeu (« Étape k : … »).

**Never:** ignorer un champ autre que `warnings` de premier niveau ; réécrire un journal ; toucher l'extension. Une ligne résumée qui portait des avertissements différents ne passe pas (limite admise, Decision du ticket).

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Avertissement nouveau | ligne sans `warnings`, rejeu avec `["carroyage serré …"]` | rejeu au bout ; bilan : « Étape k : … » avec l'avertissement nouveau | aucune |
| Avertissement disparu | ligne avec `["A"]`, rejeu sans | rejeu au bout ; bilan le dit | aucune |
| Avertissements différents | ligne `["A"]`, rejeu `["B"]` | rejeu au bout ; bilan cite A et B | aucune |
| Mêmes avertissements | ligne `["A"]`, rejeu `["A"]` | rejeu au bout, aucune phrase ajoutée | aucune |
| Autre champ différent | même `warnings`, `pages` différent | `replay.diverged` | erreur actuelle |
| Ligne résumée sans avertissement | résultat de plus de 200 octets gardé en résumé, rejeu avec un avertissement | rejeu au bout (le résultat sans `warnings` redonne taille et empreinte) ; bilan le dit | aucune |

</frozen-after-approval>

## Code Map

- `core/src/journal/summary.rs` -- `same_result(value, kept)` (l. 30) et `same_as_kept` : y ajouter la tentative sans `warnings` (ôté du rejoué ; ôté aussi de `kept` quand `kept` n'est pas un résumé, `kept_summary` dit lequel). Garder `LATE_FIELDS` tel quel, la nouvelle règle s'ajoute après. Une fonction qui rend aussi si `warnings` a été ignoré, pour que `replay.rs` sache quand écrire le bilan, vaut mieux qu'un second passage.
- `core/src/journal/replay.rs` -- boucle de comparaison (l. ~592-612, `same_result(&again, kept)` puis la tentative des radicaux) ; le bilan `warnings` (champ l. 163, phrases l. ~202-280 pour le modèle de rédaction). Écrire la phrase seulement quand les deux listes diffèrent ; lire la liste gardée en clair, « (résumé) » quand la ligne est résumée.
- `core/src/journal/tests.rs` -- tests du rejeu existants (chercher `replay.diverged` et `LATE_FIELDS` / `source_details` pour le modèle d'une ligne d'avant un champ ajouté) : un test par ligne de la matrice.
- `core/src/commands/layout_export_pdf.rs` -- `warnings` (l. ~309-312) : la doc du champ cite aussi les bogues 2 et 5 et dit qu'il n'est pas comparé au rejeu.
- `_bmad-output/initiative-cassini-mvp/deferred-work.md` -- entrées des bogues 2 et 5 (2026-12-03) : ajouter une ligne `resolution:` qui renvoie au bug 22.

## Tasks & Acceptance

**Execution:**
- [x] `core/src/journal/summary.rs` -- comparaison sans `warnings` -- critères 1 à 3.
- [x] `core/src/journal/replay.rs` -- phrase du bilan quand les avertissements diffèrent -- critères 1 et 2.
- [x] `core/src/journal/tests.rs` -- tests de la matrice, constatés rouges avant la correction pour les quatre premières lignes et la dernière -- critère 4.
- [x] `core/src/commands/layout_export_pdf.rs` et `deferred-work.md` -- doc du champ et résolutions.

**Acceptance Criteria:**
- Given `cargo test -p cassini-core --locked`, when il tourne, then il est vert.

## Implementation Notes

- `summary.rs` : `compare_result` rend `Sameness::{Same, WarningsAside, Different}` ; `same_result` inchangé (LATE_FIELDS d'abord), la tentative sans `warnings` vient après. `replay.rs` : la tentative des radicaux (bogue 12) passe aussi par `compare_result` ; la phrase du bilan (`warnings_change`) s'ajoute après les avertissements de version de chaîne. La règle vaut pour tout `warnings` de premier niveau, pas seulement `layout.export_pdf` (seule commande qui en porte aujourd'hui).
- Tests rouges avant la correction : lignes 1, 2, 3 et 6 de la matrice ; la ligne 4 (mêmes avertissements) passait déjà, la ligne 5 aussi (divergence attendue).

## Plan Change Log

## Review Triage Log

Relecture `thorough`, 2026-12-04 (blind-hunter, edge-case-hunter, verification-gap, intent-alignment). Verdicts : 2 medium, 10 low, 1 false.

- medium, patch — la phrase du bilan était écrite à chaque verdict « avertissements à part », même quand les deux listes sont égales (ligne gardée avec `"warnings": []`, rejeu sans le champ) : écrite seulement si elles diffèrent, avec un test.
- medium, patch — les résolutions ajoutées sous les bogues 2 et 5 du deferred-work les disaient réglés, alors qu'une ligne résumée (plus de 200 octets, fréquent pour un export) qui portait déjà un avertissement diverge encore s'il change ou disparaît : limite écrite en clair.
- low, patch — un `warnings` d'un autre type qu'une liste de textes était ôté quand même et lu « aucun » : ôté seulement s'il est une liste de textes, avec un test.
- low, patch — un très vieux résumé sans empreinte (comparé à la taille seule) pouvait passer par hasard une fois `warnings` ôté : pas de seconde comparaison pour lui.
- low, patch — `docs/canal-local.md` et la doc de `ReplayReport.identical` ne disaient pas que les avertissements de l'export ne sont plus comparés : une phrase chacune.
- low, reject — « (résumé) » au lieu de « aucun » pour une ligne résumée qui passe : avec la correction ci-dessus, seule une ligne à empreinte passe ainsi, et elle n'avait pas d'avertissement ; le libellé reste prudent, sans faux.
- low, reject — la règle vaut pour toute commande : seule `layout.export_pdf` rend un `warnings` de premier niveau, et la règle exige désormais une liste de textes.
- false — la Tâche dit la ligne 4 de la matrice rouge avant la correction : relevé juste, mais la correction serait d'éditer ce plan ; les notes d'implémentation disent vrai (lignes 1, 2, 3 et 6 rouges ; 4 et 5 se comportaient déjà bien).
- low, reject — les critères d'acceptation du plan sont résumés en un seul : édition du plan.
- low, reject — tests de combinaisons (radicaux du bogue 12 et avertissements, `LATE_FIELDS` et avertissements, résumé `["A"]` → rien) : aucune commande actuelle n'a à la fois des radicaux et des avertissements ; la relecture verification-gap ne relève aucun manque.
- low, reject — des avertissements différents vus avant une divergence plus loin ne figurent pas dans l'erreur : l'erreur nomme l'écart qui arrête le rejeu, comme avant.
- low, defer — le panneau QGIS ne montre aucun avertissement du rejeu (`_replay_answer`, `qgis-plugin/cassini_qgis/client.py`, ne transmet que `steps` et `identical`) : préexistant, et ce ticket interdit de toucher l'extension.
- low, reject — aucun test ne passe par `journal.replay` du canal ni par `cassini replay` : ces routes sérialisent le bilan entier, inchangées.


## Verification

**Commands:**
- `cargo test -p cassini-core --locked` -- expected : vert.
- `cargo clippy -p cassini-core --all-targets --locked -- -D warnings` et `cargo fmt --all --check` -- expected : propres.

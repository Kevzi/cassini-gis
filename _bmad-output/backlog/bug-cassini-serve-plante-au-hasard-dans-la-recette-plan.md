---
title: 'cassini serve attend la fin du préchauffage du modèle avant de rendre la main'
type: 'bugfix'
ticket: '17'
created: '2026-12-04'
status: 'built'
baseline_revision: 'ecfcaf029a8a17c48591370ab2d1cb1066d89332'
route: 'oneshot'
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

**Problem:** Après `session.hello`, `serve` lance le préchauffage du modèle dans un fil détaché (`cassini-warmup`). Si l'entrée se ferme pendant ce préchauffage, `serve` rend la main et le processus se termine pendant que ce fil est encore dans llama.cpp. Le processus meurt alors par SIGSEGV. C'est le cas du test `agent_models_lists_two_models_and_an_unknown_choice_is_refused`, avec deux faux modèles. Sur un poste, c'est aussi le cas de QGIS fermé pendant le préchauffage. Mesure du 2026-12-04, binaire de débogage sous WSL, même séquence que le test : 23 SIGSEGV (code 139) sur 500 lancements, et 0 sur 500 avec `CASSINI_NO_WARMUP=1`.

**Approach:** `serve` garde la poignée du fil de préchauffage et l'attend avant de rendre la main, à la fin de la session comme sur une erreur du canal. Le préchauffage reste détaché du canal pendant la session (AD-4 inchangé). Un préchauffage relancé par un second `session.hello` est attendu lui aussi. Les tests qui lancent `serve` montrent en clair le signal qui a tué le processus (affichage de `ExitStatus`, pas sa forme de débogage), et la recette pose `RUST_BACKTRACE=1` pour la trace d'un panic. Aucun changement de l'extension : elle ferme déjà l'entrée et attend 3 s, puis QGIS arrête le noyau.

</frozen-after-approval>

## Implementation Notes

Route oneshot : environ 90 lignes, dans `core/src/serve/plans.rs` (`warm` rend la poignée), `core/src/serve.rs` (les poignées gardées dans `State`, attendues après la boucle), `core/src/serve/tests.rs` (un test déterministe : un compositeur dont le préchauffage dure 300 ms et lève un drapeau ; au retour de `serve`, le drapeau doit être levé), `cli/tests/end_to_end.rs` (trois messages d'échec en `{}`), `.github/workflows/recette.yml` (`RUST_BACKTRACE: 1` sur le job `noyau`).

Fait le 2026-12-04 :
- `core/src/serve/plans.rs` : `warm` rend la poignée du fil (`Option<JoinHandle<()>>`).
- `core/src/serve.rs` : `State.warmups` garde les poignées ; après la boucle et la fermeture du canal externe, elles sont attendues, panic ignoré.
- `core/src/serve/tests.rs` : `serve_waits_for_the_warmup_before_returning_when_the_input_closes`, qui échoue sur `ecfcaf02` (« serve a rendu la main avant la fin du préchauffage ») et passe après.
- `cli/tests/end_to_end.rs` : les trois messages « serve a échoué » affichent `ExitStatus` en clair (`signal: 11 (SIGSEGV)` au lieu de `unix_wait_status(139)`).
- `.github/workflows/recette.yml` : `RUST_BACKTRACE: 1` sur l'étape des tests du noyau.
- Mesures : 500 lancements du binaire corrigé, même séquence que le test, 500 codes 0 (contre 23 SIGSEGV sur 500 avant). Suites `cassini-core` (1160), `cassini`, `cassini-ai` vertes hors deux tests instables préexistants, hors du changement : `plan::tests::fingerprints_are_checked_when_declared_and_refuse_a_changed_file` (cassini-ai, échoue sous charge, 0/40 seul) et `an_autonomous_call_while_another_session_holds_the_lock_is_read_only` (cli/tests/mcp.rs, 3/60, verrou du journal pas encore vu libéré). Clippy des quatre crates du noyau propre ; celui de l'espace entier demande les bibliothèques de Tauri, absentes de ce poste, et reste à la recette.
- Après la relecture : les poignées passent dans `Warmups`, attendues à sa destruction (sortie normale, erreur du canal, et panic qui défait la boucle) ; test `serve_waits_for_the_warmup_before_returning_on_a_channel_error` ; répétition versionnée `serve_never_dies_while_warming_up_on_repeated_runs` (`#[ignore]`, `CASSINI_REPEAT`), 200 lancements verts ; commentaire de `recette.yml` ramené à ce que font les tests.

## Review Triage Log

Relecture `thorough`, quatre lentilles, 2026-12-04. Verdicts : 1 medium, 4 low, 3 false.

- medium, patch — un panic dans la boucle sortait sans attendre le préchauffage (edge-case, blind, intent) : `Warmups` attend ses fils à sa destruction, ce qui couvre aussi le déroulement d'un panic.
- low, patch — la sortie sur erreur du canal n'avait pas de test (verification-gap, blind) : test ajouté.
- low, patch — la mesure des 500 lancements n'était pas reproductible depuis le dépôt (blind, intent) : test `#[ignore]` versionné.
- low, patch — le commentaire de `recette.yml` disait que tout test nomme le signal ; seuls ceux de `serve_with_models` le font : commentaire corrigé. Les autres tests de `cli/tests` (parity, mcp, `child.wait`) restent en `success()` : reporté.
- low, patch — la section Vérification citait un clippy de l'espace entier non lancé, et une note propre à ce poste : corrigées.
- false — « un second `session.hello` relance un préchauffage » (edge-case, blind) : `hello` le refuse par `session.already_started` avant `warm_due` (test `a_second_hello_is_refused`). La phrase de l'Intent décrit un cas qui n'existe pas ; le `Vec` est sans effet.
- false — « l'attente sans limite bloque la fermeture de QGIS » (edge-case, blind, intent, verification-gap) : l'Intent l'accepte. L'extension ferme l'entrée, attend 3 s, puis QGIS arrête le noyau, qui est tué au lieu de planter.
- false / rejeté low — test faussé si `CASSINI_NO_WARMUP` est posé, préchauffage qui panique sans test : variable jamais posée en recette ; `let _ = join()` ne peut pas faire échouer la session.

## Verification

**Commands:**
- `cargo test -p cassini-core --lib serve_waits_for_the_warmup` -- expected : le test de fin d'entrée échoue sur `ecfcaf02`, passe après ; le test d'erreur du canal passe.
- `cargo test -p cassini-core -p cassini-ai -p cassini -p cassini-training --locked`, `cargo clippy -p cassini-core -p cassini-ai -p cassini -p cassini-training --all-targets --locked -- -D warnings`, `cargo fmt --all --check` -- expected : verts (clippy de l'espace entier : à la recette).
- `cargo test -p cassini --test end_to_end -- --ignored serve_never_dies_while_warming` (500 lancements par défaut) -- expected : vert.

---
title: 'Canal des ordres : réponse mal formée, code d erreur de l extension, annulation non écrite'
type: 'bugfix'
ticket: '15'
created: '2026-11-30'
status: 'built'
baseline_revision: 'dacbd4a5ecd2f949c5020276a4d0fad075134bc3'
route: 'full'
route_source: 'auto'
risk: 'high'
review: 'thorough'
review_source: 'pinned'
lenses_ran: ['quick','edge-case-hunter','verification-gap']
review_loop_iteration: 0
context: ['{project-root}/_bmad-output/initiative-cassini-mvp/epic-registre-projet-import/epic-registre-projet-import-retrospective.md']
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Dans `Channel::execute` (`core/src/serve.rs`), une réponse d'extension portant l'id de l'ordre mais sans résultat ni erreur valides n'est jamais soldée : le noyau lui répond par une erreur et attend sans fin ; `delegated_error` recopie `data.code` sans contrôle, donc l'extension peut produire un code du noyau (`registry.cancelled`, `session.busy`) ; `request.cancel` répond `cancelled: true` même si l'écriture vers l'extension a échoué (relecture de rattrapage de 2.11, C1, C2, C3, C5).

**Approach:** Solder l'étape en erreur typée quand la réponse nomme l'ordre sans issue valide ; n'accepter comme code d'extension qu'un code du domaine `qgis.` à la forme contrôlée, sinon `order.failed` ; n'armer l'annulation que si sa notification est partie ; ajouter les deux tests manquants.

## Boundaries & Constraints

**Always:** Aucun changement de protocole ni de schéma : mêmes méthodes, mêmes champs. Une extension conforme (codes `qgis.*`) voit un comportement identique. Une réponse arrivée après une annulation ne change toujours pas l'issue (`cancelled`). Le noyau reste sans GPL/LGPL et sans réseau. `cargo fmt` et `cargo clippy` sans avertissement.

**Décisions (2026-11-30, tranchées au mieux du projet) :** (1) pas de délai global d'ordre : une extension gelée reste attendue, car aucune durée d'une commande QGIS n'est bornée aujourd'hui ; ce risque est accepté et écrit dans `docs/canal-local.md`, l'utilisateur peut annuler une commande annulable et fermer l'entrée libère tout ; (2) un code d'extension valide suit `^qgis\.[a-z][a-z0-9_]*$`, 64 caractères au plus ; sinon l'étape porte `order.failed` et le message garde le code reçu entre guillemets, borné à 200 caractères ; (3) une réponse qui nomme l'ordre sans issue valide solde l'étape avec le code `order.malformed_reply` ; (4) échec d'écriture de l'annulation : l'état n'est pas armé et la requête reçoit `request.not_sent`, la panne restant tenue par `Link` ; (5) le délai de 5 s est figé par un test.

**Never:** Ne pas toucher à `journal`, au rejeu, au catalogue ni à l'extension Python. Ne pas traiter C4 (jointure du fil de lecture) ni C6 (constats non vérifiés). Pas de nouvelle dépendance.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Réponse sans issue | réponse à `core-1` avec `error` non objet, ou ni `result` ni `error` | étape en erreur `order.malformed_reply`, l'exécutant est libéré | journalisée comme une erreur d'étape |
| Même réponse après annulation | annulation en cours, puis réponse mal formée | issue `cancelled`, inchangée | — |
| Code d'extension conforme | `data.code = "qgis.layer_missing"` | code conservé | — |
| Code usurpé ou mal formé | `registry.cancelled`, `session.busy`, `""`, 200 caractères | étape `order.failed`, message cite le code reçu tronqué | pas d'erreur de canal |
| Annulation non écrite | sortie cassée pendant `request.cancel` | pas d'état d'annulation, `request.not_sent` | panne tenue, la boucle sort |
| Grâce par défaut | `CANCEL_GRACE` | vaut 5 s | — |
| Refus sur journal ouvert | une étape journalisée, puis commande annoncée non exécutable | une seule ligne au journal, numéro d'étape suivant inchangé | `registry.unavailable` |

</frozen-after-approval>

## Code Map

- `core/src/serve.rs` -- `Channel::execute` (l. 745-877) : branche `classify` (l. 824) à compléter ; `delegated_error` (l. 728) ; `request_cancel` (l. 655, `send_or_fail` ignoré l. 692) ; `classify` (l. 464) à réutiliser sans le changer ; `CANCEL_GRACE` (l. 50).
- `core/src/serve/tests.rs` -- harnais `Client` (l. ≈2185 avant 5.63, cherche `struct Client`), `an_answer_that_never_comes_is_given_up_after_the_grace`, `an_unannounced_qgis_command_is_refused_and_not_journaled`, tests d'erreur d'extension (`qgis.layer_missing`, `qgis.failed`) : modèles.
- `core/src/registry.rs` -- `RegistryError::Delegated{code,message}` : ne pas changer.
- `docs/canal-local.md` -- section des ordres : dire la forme des codes, la réponse mal formée et l'attente non bornée.
- Codes réellement émis par l'extension : `qgis.cancelled`, `qgis.busy`, `qgis.gesture_failed`, `qgis.gesture_unknown`, `qgis.layer_missing` (`client.py:93-95`, `style_gestures.py:44`).

## Tasks & Acceptance

**Execution:**
- [ ] `core/src/serve.rs` -- règle du code d'extension (fonction pure testable) et appel dans `delegated_error` -- C2
- [ ] `core/src/serve.rs` -- dans `execute`, une réponse sans issue valide portant `order_id` solde l'étape (`order.malformed_reply`), l'annulation en cours primant -- C1
- [ ] `core/src/serve.rs` -- `request_cancel` : n'armer `cancelling` que si `send_or_fail` réussit, sinon `request.not_sent` -- C3
- [ ] `core/src/serve/tests.rs` -- un test par ligne de la matrice, plus `CANCEL_GRACE == 5 s` et le refus sur journal ouvert -- C5
- [ ] `docs/canal-local.md` -- forme des codes, réponse mal formée, attente non bornée assumée

**Acceptance Criteria:**
- Given une extension qui répond mal à un ordre, when la réponse nomme l'ordre, then la session répond à la commande par `order.malformed_reply` et accepte la suivante.
- Given un code d'extension réservé ou mal formé, when l'ordre échoue, then le journal porte `order.failed`.
- Given une extension conforme, when un ordre réussit ou échoue avec `qgis.*`, then les sorties du noyau sont identiques à celles d'avant.

## Implementation Notes

Environnement de build du poste (PowerShell, pas Git Bash) : `$env:PATH += ';C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja'`, `$env:CARGO_TARGET_DIR='C:\ct-5-57g'`, `$env:VULKAN_SDK='C:\VulkanSDK\1.4.363.0'`, `$env:LIBCLANG_PATH='C:\Users\kevin\Downloads\Projet code\outils-cassini\libclang\clang\native'`, `$env:CMAKE_GENERATOR='Ninja'`. Profil release obligatoire (le profil debug échoue dans `llama-cpp-sys-2`). Ne supprimer aucun cache de compilation. Ne rien commiter ni pousser : le parent s'en charge.

## Plan Change Log

## Review Triage Log

Passe 1 (thorough : quick, cas limites, trous de vérification ; la lentille adversariale n'a pas démarré, son lancement a été refusé par le système, et elle n'a pas été relancée) : 0 high, 3 medium, 4 low corrigés, le reste rejeté.

| Constat | Verdict | Route | Preuve / action |
|---|---|---|---|
| Le test de l'annulation non écrite ferme l'entrée à 300 ms : il passe même sans la sortie anticipée sur `link.failure` ; `RefusesTheCancel` suppose une ligne par `write` | medium | patch | test réécrit : entrée laissée ouverte, attente bornée par sondage du journal, écrivain qui découpe les lignes |
| `is_malformed_reply_to` teste `contains_key("method")` alors que `classify` traite un `method` non chaîne comme absent : une réponse `"method":5` sans issue valide attend sans fin | medium | patch | `as_str().is_none()` ; cas `"method":5` ajouté au test |
| Rien ne prouve qu'un message `core-1` avec `method`, ou une réponse mal formée à un autre id, ne solde pas l'étape | medium | patch | test `a_real_request_or_an_answer_to_another_id_does_not_settle_the_step` |
| Branches `data.code` absent ou non chaîne non testées | low | patch | cas `42` et erreur sans `data` ajoutés |
| Branche `caller_lost` : l'annulation est armée même si sa notification n'est pas partie | low | patch | armée seulement si l'envoi réussit |
| Sortie anticipée sur `link.failure` hors du texte des tâches | false | rejeté | la ligne « panne tenue, la boucle sort » est dans la matrice figée ; le test l'exerce désormais |
| Sortie anticipée : étape non annulable journalisée `cancelled`, ordre envoyé sur panne déjà tenue, étapes suivantes soldées une à une | low | rejeté | la session est déjà en panne ; les chemins `!send_or_fail` existants journalisaient déjà `cancelled` ; corriger ajoute une issue `order.lost` |
| Étape soldée sur réponse mal formée sans notification d'annulation à l'extension | low | rejeté | extension déjà fautive ; un ordre suivant reçoit `qgis.busy` au pire |
| Id de réponse numérique ou nul : jamais soldé | low | rejeté | l'extension renvoie l'id tel que reçu ; attente non bornée assumée et documentée |
| Message d'extension non borné, caractères de contrôle ; `data.message` non chaîne | low | rejeté | comportement d'avant le ticket, hors de l'intention |
| Chemin relais externe de `request.not_sent` non testé | low | rejeté | `request_cancel` est le même code pour les deux chemins |
| Test de l'état « non armé » en lui-même | low | rejeté | couvert par le test de sortie anticipée réécrit, qui échoue si l'état était armé sans écriture |

## Design Notes

La réponse mal formée se reconnaît sans changer `classify` : la ligne n'a pas de `method`, son `id` égale l'id de l'ordre, et `classify` rend `Err`. Un message de `core-1` qui serait une vraie requête garde `method` et suit le chemin actuel.

## Verification

**Commands:**
- `cargo test --release -p cassini-core --features cassini/gpu` (environnement de build des outils locaux) -- expected: tout vert, les nouveaux tests inclus
- `cargo test --release --workspace --features cassini/gpu` -- expected: tout vert
- `cargo fmt --all --check` et `cargo clippy --release --workspace --all-targets` -- expected: sans avertissement

---
epic: epic-registre-projet-import
date: 2026-11-30
verdict: accepted-with-open-items
criteria: declared
headless: false
---

# Rétrospective de l'epic 2 — Registre de commandes et journal rejouable (reprise du 2026-11-30)

Cette version remplace celle du 2026-10-15 (verdict `rejected`, motif : 2.11 inachevé). Les constats F1 à F24 de la première passe ont été revérifiés un par un contre le code à `1ffad3c`.

## Epic summary

Interactif. Aucune préoccupation particulière donnée par le propriétaire.

| Ticket | Titre | Statut | Risque, relecture | Baseline du plan |
|---|---|---|---|---|
| 2.1 | Traceur : crate `cassini`, `system.about` | built | medium | `6a04be4` |
| 2.2 | Une commande sans toucher un fichier partagé | built | high | `8083c60` |
| 2.3 | Contrat complet contrôlé par le registre | built | medium | `c8906bf` |
| 2.4 | Validation, erreurs typées, exécutant abstrait | built | medium | `b543b01` |
| 2.5 | Journal en écriture, ajout seul, verrou | built | high | `a180454` |
| 2.6 | Rejeu par `cassini replay` | built | high | `5cb8555` |
| 2.7 | Canal local `cassini serve` | built | high | `7f55dd5` |
| 2.8 | Parité `run` / `serve` | built | medium | `bedbd71` |
| 2.9 | Passe de nettoyage | built | low | `629d811` |
| 2.10 | Suite de bout en bout | built | medium | `e30262b` |
| 2.11 | Ordres noyau→extension et annulation | built | high, `quick` | `5cc2361` |
| 2.12 | Bug : rejeu en même session | built | high, `thorough` | `962a1d4` |
| 2.13 | Journal chaîné par empreinte | built | high, `thorough` | `46104c5` |
| 2.14 | API publique du registre, programme composé | built | high, `thorough` | `331cbd0` |

- **Tickets inachevés (`pending_tickets`)** : aucun. Les 14 sont au statut `built`, état `review` ; aucun n'est `done`.
- **Plages** : les plans sont ordonnés par baseline, chaque plage va jusqu'à la baseline suivante ; la plage de 2.14 va jusqu'à `HEAD` (inférée). Le travail de l'epic est mêlé aux commits des autres epics (le catalogue 10.x a modifié `journal`), donc je n'ai pas relancé `git_evidence.py` : les commits cités ci-dessous sont ceux trouvés par `git log -S` pour chaque constat.
- **Inventaire** : fichier de l'epic (Done when présent), 14 plans avec leur Review Triage Log, `tickets.toml`, première rétro, `deferred-work.md`. **Journaux de session absents** : pas d'analyse des leçons de processus tirées des sessions.
- **Méthode de la reprise** : un sous-agent en lecture seule a revérifié F1–F24 à `1ffad3c`. Ses constats « tient encore » et « indéterminé » ne sont pas tous relus par moi ; ils sont marqués.

## Findings

### A. Constats de la première passe : état à `1ffad3c`

| # | Constat | État | Preuve |
|---|---|---|---|
| F1 | Ligne de journal tronquée rend le rejeu aveugle | **corrigé** | `76d08f4` ; `JournalError::UnreadableLine{step}`, `journal/mod.rs:79,96,1783` |
| F2 | Gros résultats comparés par leur taille | **corrigé** | `76d08f4` ; empreinte dans `journal/summary.rs:49-91` ; anciens journaux comparés par taille (`summary.rs:28-30`) |
| F3 | `size`/`modified` jamais relus | **corrigé** | `76d08f4` ; `journal/mod.rs:1915-1940` |
| F4 | Commande annoncée mais inexécutable, erreur journalisée | **corrigé** | 2.11 (`efa2979`) ; `check_available` avant exécution, `serve.rs:1125-1147`, `serve/calls.rs:70`. « Avant écriture au journal » déduit de l'ordre d'appel, non confirmé par un test |
| F5 | Pas d'ordres sortants ni d'annulation | **corrigé** | 2.11 ; `request.cancel` `serve.rs:584-586`, étape annulée `cancelled:true` `journal/mod.rs:942-998` |
| F6 | `path_params`/`output_params` non contrôlés | **corrigé** | `76d08f4` ; `contract.rs:308-345` |
| F7 | Projet de test copié, `canonical` recodée | **tient** | copies dans `journal/tests.rs:22`, `serve/tests.rs:17`, `cli/src/lib.rs:1026`, 4 fichiers de `cli/tests` ; `canonical` recodée `cli/tests/parity.rs:20` |
| F8 | `ErrorReport` en littéral, `$ref` deux fois | **tient** | `cli/src/lib.rs:138,223,586`, `serve.rs:81` ; gardes `contract.rs` (8) et `plan.rs:602` (16) |
| F9 | `journal.rs` trop gros | **corrigé en partie** | découpé (`canonical`, `paths`, `summary`), mais `journal/mod.rs` fait encore 2 369 lignes (tests à part : 8 141) ; `registry.rs` 1 248 |
| F10 | Cycle `error` ↔ `journal` | **tient** (non relu côté `journal`) | `error.rs` importe `JournalError`, `PlanError`, `RegistryError` |
| F11 | Quatre formes d'erreur | **tient** | `JournalError`, `RegistryError`, `PlanError`, `RpcError` |
| F12 | Montée de version casse le rejeu de `system.about` | **tient**, reporté | `deferred-work.md:143-146` |
| F13 | `p.qgz` et `p.qgs` partagent `p.cassini` | **tient**, reporté | `journal/mod.rs:1228-1241`, `deferred-work.md:148-150` |
| F14 | Rejeux simultanés | **tient**, reporté | `deferred-work.md:152-154` ; repli `replay-<n>/` seulement (`journal/mod.rs:1945-1955`) |
| F15 | Journal reçu d'ailleurs exécuté tel quel | **indéterminé** | chemin de rejeu non relu, aucune décision de confiance trouvée (R6) |
| F16 | `serve` : ligne sans borne, U+FFFD, `id:null` | **tient** (notifications sans `id` non revérifiées) | `serve.rs:157,482` |
| F17 | `session.hello` sans mode sur projet verrouillé | **corrigé** autrement | `read_only` booléen (`serve/tests.rs:203-212`) plus `journal_chain` ; pas le champ `mode` demandé |
| F18 | Windows : casse et `\\?\` | **tient**, reporté | `deferred-work.md:156-158`, `paths.rs` sans gestion |
| F19 | Messages serde recopient la valeur | **tient**, reporté (non relu) | `deferred-work.md:160-162` |
| F20 | Parité et bout en bout peu probants | **accepté**, non relu | tests présents, contenu non rouvert |
| F21 | « Toute exécution est journalisée » contre `--project` facultatif | **indéterminé** | aucune réconciliation trouvée |
| F22 | `step:k` contre `out:<k>.<n>` | **tient** | `docs/regle-de-redaction-des-commandes.md:42` dit toujours « provisoire » |
| F23 | `WriteOutputParams.out` au schéma | **tient**, reporté | `test_commands.rs:57`, sous `cfg(test)` |
| F24 | 2.9 et 2.10 construits avant 2.11 | **sans objet** | 2.11 construit ensuite ; leçon retenue, voir D3 |

### B. Nouveaux constats de cette reprise

| # | Constat | Source | Disposition |
|---|---|---|---|
| N1 | **2.11 (risque high, rejeu et canal) n'a eu qu'une relecture `quick`**, six constats low rejetés dont deux touchent le canal : `serve` attend la fin de lecture si la sortie casse, `delegated_error` invente `order.failed` et garde le code de l'extension tel quel. La règle `thorough` pour les entrées high date de la rétro de l'epic 9 (CLAUDE.md §8), postérieure à 2.11 | plan 2.11, Review Triage Log | Rattrapage `thorough` sur 2.11 (annulation, sortie cassée) ; même action que A5 de la rétro agent-et-mcp |
| N2 | 2.13 : trois reports (lecture concurrente = fausse rupture `unreadable`, rupture non acquittable, `chain`/`prev` non contrôlés en valeur) ; la dernière ligne modifiée n'est pas détectable (limite assumée du change) | plan 2.13, triage | Accepter la limite ; reports à confirmer dans `deferred-work.md` |
| N3 | 2.14 : un champ de sortie du programme officiel élargi (3 champs) et `system.about` modifiée, notés « à confirmer par le propriétaire » | plan 2.14, triage n° 13 | À confirmer |
| N4 | 2.12–2.14 : relecture `thorough` à quatre ou deux lentilles, constats corrigés et rejets motivés ; le journal est le mieux relu de l'epic | plans 2.12–2.14 | Rien à faire |
| N5 | Fichiers énormes restants : `journal/mod.rs` 2 369 lignes, `registry.rs` 1 248, `serve.rs` 1 194 (production seule depuis 5.63) | tailles relevées | À reporter à un prochain balayage (journal, registre) |

## Behavior verification

Pas de nouvel essai bout en bout lancé pour cette reprise. Preuves disponibles de la même journée : `cargo test --release --workspace --features cassini/gpu`, 45 suites vertes après 5.63 ; sondes QGIS `probe_program_trust.py` (RÉSULTAT OK, programme officiel `cassini 0.1.5` lancé par le vrai canal) et `probe_demo.py` (VERDICT OK, rejeu identique de 9 étapes). Ces sondes exercent le journal et le rejeu sur le noyau installé ; elles ne couvrent pas une ligne tronquée, un rejeu concurrent ni la casse de chemin Windows.

## Previous-retro follow-through

Rétro de la même epic, 2026-10-15 :

| Action | Landed ? | Preuve |
|---|---|---|
| R1 construire 2.11 (F4, F5, F17) | oui | `efa2979` |
| R2 rejeu robuste (F1–F3) | oui | `76d08f4` |
| R3 contrôle de `path_params`/`output_params` | oui | `76d08f4`, `contract.rs:308-345` |
| R4 découper `journal.rs`, mutualiser, sortir du cycle | en partie | découpage fait, mutualisation et cycle non (F7, F10) |
| R5 réconcilier la spec (F21, F22) | aucune preuve trouvée | règle 9 inchangée |
| R6 trancher confiance au journal reçu et borne de ligne | aucune preuve trouvée | F16 ouvert, F15 non relu |
| R7 tenir l'ordre `after` | oui | 2.12–2.14 construits dans l'ordre des `after` |
| R8 reporter F12–F14, F18, F19, F23 | oui | `deferred-work.md:143-166` |

## Action items

Proposés, non appliqués.

| # | Action | Constats | Propriétaire |
|---|---|---|---|
| A1 | Trancher la confiance envers un journal venu d'ailleurs (F15) et poser une borne de ligne sur `serve` (F16) avant toute diffusion de projets avec journal | F15, F16 | Propriétaire, puis ticket |
| A2 | Réconcilier la spec : énoncé de R4 contre `--project` facultatif, forme unique de référence entre étapes, règle 9 de la documentation | F21, F22 | Propriétaire, `bmad-architecture` |
| A3 | Relecture `thorough` de rattrapage sur 2.11 | N1 | Dev (avec A5 de la rétro agent-et-mcp) |
| A4 | Prochain balayage : mutualiser le projet de test et `canonical` de test, `ErrorReport` unique, découper `journal/mod.rs` (2 369) et `registry.rs` (1 248), sortir `error` du cycle | F7–F10, N5 | Dev |
| A5 | Confirmer le champ de sortie élargi du programme officiel et les reports de 2.13 | N2, N3 | Propriétaire |
| A6 | Passer les 14 tickets de `built` à `done` quand A1 et A3 seront tranchés ou reportés explicitement | — | Propriétaire, `bmad-ticket` |

## Acceptance verdict

**Accepté avec points ouverts**, critères **déclarés** (Done when de l'epic). Aucun ticket inachevé : le motif du verdict `rejected` du 2026-10-15 a disparu.

1. Contrat complet : **tenu** (`contract.rs`, test du registre réel).
2. Aucun fichier partagé : **tenu** (`build.rs`, `inventory`).
3. Même résultat par CLI et canal : **tenu**, y compris les commandes déléguées à QGIS depuis 2.11 (sonde réelle du jour).
4. Rejeu identique après fermeture et réouverture : **tenu**, renforcé (F1–F3 corrigés, empreinte des gros résultats, chaîne d'empreintes, 2.12). Rejeu de 9 étapes identique sous QGIS réel.
5. Journal lisible à côté du projet : **tenu**.

Points ouverts nommés : A1 (confiance au journal reçu, borne de ligne), A2 (spec), A3 (relecture de 2.11), A4 et les reports F12–F14, F18, F19, F23. Aucun ne remet en cause R1 à R5, la licence ni la séparation civil/défense du noyau (non rouvert ici : aucune dépendance ajoutée par cet epic hors `schemars`, `inventory`, `sha2`, licences données).

## Open questions

1. F15 : un journal reçu d'un tiers doit-il être refusé, ou rejoué avec avertissement seulement ?
2. Les constats marqués « non relu » (F10, F16 partiel, F19, F20) viennent du sous-agent ; à rouvrir avant d'en faire des tickets.
3. Aucun journal de session : pas de leçon sur ce qui a été essayé et abandonné.

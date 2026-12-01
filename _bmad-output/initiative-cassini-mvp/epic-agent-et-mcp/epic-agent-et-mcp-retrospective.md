---
epic: epic-agent-et-mcp
date: 2026-11-29
verdict: accepted-with-open-items
criteria: declared
headless: false
---

# Rétrospective de l'epic 5 — Agent en langage naturel et serveur MCP

Légende : ✔ vérifié à la source par cette rétro (fichier relu, commande exécutée) ; ○ rapport relevé dans un plan ou un document, non revérifié.

## Epic summary

Interactif, décisions prises d'avance avec le propriétaire : (1) « un point à peser ? » : rien de particulier, analyse standard ; (2) pas de discussion d'équipe (phase 3 sautée) ; (3) rétro lancée sur HEAD `381c949`.

**Tickets inachevés (`pending_tickets`) : aucun** ✔ (`tickets.py status` : `counts` = 61 au total, 28 `done`, 33 `review`/`built`, 0 `planned`). La règle « rejeté » ne joue pas.

**Tickets finis par le build mais pas encore `done` (statut `built`, état `review`), 33 :** 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.10, 5.11, 5.12, 5.13, 5.15, 5.16, 5.17, 5.18, 5.19, 5.20, 5.21, 5.40, 5.42, 5.43, 5.44, 5.45, 5.46, 5.47, 5.48, 5.49, 5.50, 5.51, 5.52, 5.53, 5.54, 5.56, 5.57. ✔

**Tickets `done` (28) :** 5.7, 5.8, 5.9, 5.14, 5.22 à 5.39, 5.41, 5.55, 5.59, 5.60, 5.61, 5.62. ✔ Le ticket 5.58 n'existe pas dans `tickets.toml` (voir F3) ; les 61 entrées couvrent les identifiants 1 à 62 moins 58.

Risque : 39 entrées `high`, 18 `medium`, 4 `low` (`tickets.toml`) ✔. Les relectures `thorough` exigées par CLAUDE.md §8 pour les entrées `high` sont comptées en F7.

**Plages de diff.** Les 65 plans portent un `baseline_revision` ; 60 se résolvent, **5 sont introuvables** dans le dépôt (5.1 à 5.5 : `efa849f`, `51703a1`, `253939e`, `9846ce9`, `1e100c9`, `git rev-parse` échoue ; le premier commit du dépôt date du 2026-10-09 et s'appelle « initialise le dépôt ») ✔. La plus ancienne baseline résoluble est `d9de48e` (5.11) ; la plage `d9de48e..HEAD` compte **593 commits dont 108 fusions (96 mesurées)** ✔ (`git_evidence.py`). L'historique est partagé avec les epics 2, 4, 6, 7, 9, 10 et 11 : très peu de sujets de commit nomment un `5.N` entre parenthèses (par exemple `e411591` 5.52, `31d1320` 5.51, `394c894` 5.60/61/62, `99706ed`/`96a1e4e` pour les plans 5.57b et 5.58).
**Portée réduite, déclarée :** l'attribution fichier par ticket n'est pas possible sur 593 commits partagés. Les vues agrégées sont donc faites sur les **chemins propres à l'agent** (`training/`, `ai/`, `core/src/serve.rs`, `core/src/agent_inventory*`, `cli/src/mcp.rs`, `cli/src/lib.rs`, `qgis-plugin/cassini_qgis/panel.py` et `summary.py`) et sur les plans, pas sur chaque plan à sa plage. Plans sans baseline résoluble (5.1 à 5.5) : aucune preuve de commit ni de diff, enregistré.

**Inventaire disponible :** fichier de l'epic (Done when présent, 6 critères), `tickets.toml`, 65 plans (dont 11 sans lien de ticket, F3), 2 fichiers `bug-*.md` d'entrée, `deferred-work.md` (103 entrées de cet epic sur 299), rétro de l'epic précédent (`epic-facade-qgis-retrospective.md`, 2026-10-17), `git_evidence.py`, code courant, journaux de résultats des plans.
**Inventaire manquant :** journaux de session absents (aucun cherché ni trouvé) : les leçons de processus tirées des sessions ne sont pas analysées, ce qui a été essayé puis abandonné n'est connu que par les plans. Pas de revue `bmad-review` invoquée (je tourne comme sous-agent, sans relecteurs parallèles) : les lentilles ont été appliquées **en ligne sur les agrégats** (taille, ordre `after`, journaux de tri, travail reporté), **pas sur chaque hunk du diff**. Aucun modèle GGUF lancé, pas de QGIS (consigne) : tous les scores de recette sont ○.

## Findings

### A. Vues agrégées

| # | Gravité | Vue | Constat | Source | Disposition |
|---|---|---|---|---|---|
| F1 | majeur | Taille | **`training/src/families.rs` : 19 658 lignes** (aucun avertissement de gravité du build), dont ~10 700 de code avant le premier `#[cfg(test)]` (l. 10683) et ~9 000 de tests dans le même fichier ; +21 533 / −1 866 sur 65 commits depuis `d9de48e`. Même crate : `inventories.rs` 4 480 lignes (+4 577, tests dès l. 4005), `lib.rs` 1 957. `training/entrainement/pipeline.py` 1 857 lignes (96 Ko, 75 fonctions ou classes). Côté agent : `ai/src/plan.rs` 3 036 (+2 532), `core/src/agent_inventory.rs` 1 744 + `sorted_view.rs` 1 597, `panel.py` 2 352 (+2 034 −349). Chaque ticket n'ajoute qu'une famille ; personne n'a vu le fichier entier. ✔ | `wc -l` ; `git_evidence.py d9de48e..HEAD` ; `grep -n '#\[cfg(test)\]'` | **Fix now** : action A1 (découper par thème, tests en `training/tests/`) |
| F2 | majeur | Taille / ménage | **Le ménage de l'epic (5.8, `160b385`, 2026-10-31) précède 30 tickets.** Son `after` ne nomme que 5.1 à 5.31 (hors 5.10, 5.15, 5.17, 5.22, 5.23) ; 5.33 à 5.62 (barres, grammaires, garde-fous, ré-entraînements, vue triée) n'ont **aucun balayage** : `core/src/serve.rs` est passé de 1 416 lignes (rétro de l'epic 9, F10) à **5 038** (1 192 de code, le reste en tests), `core/src/journal/mod.rs` 2 369, `core/src/journal/tests.rs` 8 141. `docs/entrainement-du-modele.md` : 3 476 lignes / 278 Ko, 96 commits (F11). ✔ | `tickets.toml` entrée 8 `after` ; `story-refactor-sweep-plan.md` ; `wc -l` | **Fix now** : A2 (un second ménage, `after` = tous les tickets de l'epic) |
| F3 | majeur | Traçabilité | **11 plans orphelins et un ticket fantôme.** `tickets.py status` ignore `plan-5-53-2-barre-de-non-oubli`, `plan-5-53-3-barres-elargies`, `plan-5-53-3-lot-2`, `plan-5-53-3-lot-3`, `plan-5-53-4-formulations-terrain`, `plan-5-54-lot-2-familles`, `plan-5-54-seance-2`, `plan-5-54-seance-3`, `plan-5-57b-garde-fou-champ-absent-vue-triee`, `plan-5-58-familles-bdtopo-jumeaux-valeurs-couche-principale` (« ticket '' names no entry », champ `ticket: ''`) et un plan de l'epic export-et-demo. Le plan 5.58 (`status: built`, baseline `96a1e4e`, commits `3cabf06`, `ead7cd0`, `79aaf15`, `8caf85d`) n'a **aucune entrée** dans `tickets.toml` ni mention dans l'epic. Ces plans portent pourtant du code (training, garde-fou) et des relectures ; le tableau de bord ne les compte pas. ✔ | `tickets.py status` (`problems`) ; `plan-5-58-…md` l. 1-7 ; `grep 5.58 tickets.toml` vide | **Fix now** : A3 |
| F4 | moyen | Spec → implémentation | **33 tickets sur 61 attendent `done`**, dont tous les premiers (5.1 à 5.6), et 5.1 à 5.5 n'ont plus de baseline : leur diff est invérifiable, seul le texte des plans fait foi. Pas de défaut de livraison, un défaut de clôture : plus rien ne distingue « construit puis oublié » de « en attente d'une décision ». ✔ | `tickets.py status` ; `git rev-parse` des cinq baselines | A10 |
| F5 | majeur | Spec → implémentation | **5.50 est `built` avec son critère d'acceptation non tenu.** Barre de la recette du gros projet : 16/20. Mesure : **14/20 sur CPU et sur GPU** (plan, l. 78) ; le plan dit lui-même que dans ce cas « le ticket reste ouvert : aucune barre n'est abaissée » (l. 72). Une v2 de la recette (`gros-annecy-v2.json`) réécrit trois phrases après lecture des résultats de la v1 (disclosé dans `docs/entrainement-du-modele.md` ~l. 763-772) : **16/20 CPU, 15/20 GPU**, durées prises machine chargée. Première composition 90,3 s (CPU) et 39,9 s (GPU) en v1, 84,8 s et 41,2 s en v2 : le Done when 6 (« moins de 30 s dès la deuxième demande ») tient sur la médiane (26,9 s CPU) ○ mais pas sur la première. **Aucune nouvelle mesure du gros projet après 5.57 à 5.62 ni après l'installation de base-22-2.** ✔ pour le texte, ○ pour les chiffres | plan 5.50 l. 72, 78 ; `docs/entrainement-du-modele.md` l. 705-790 ; `deferred-work.md` l. 1179 | **Fix now** : A4 (décision du propriétaire + re-mesure) |
| F6 | moyen | Spec → implémentation | **Done when 4 : « Claude, GPT et Gemini pilotent la session ».** 5.27 est `done` mais la phrase de démo n'a jamais abouti avec Gemini CLI (503 puis quota épuisé, 9 échecs, plan l. 96-98) ; critère 1 « non tenu » reconnu en triage (l. 119), clôture décidée par le propriétaire. Le relais lui-même est prouvé (catalogue reçu, `project.inventory`, rejeu identique). Antigravity CLI (famille Gemini) a ensuite été utilisé en 5.30 (17 appels ○ `deferred-work.md` l. 570) après la correction des noms d'outils (`505795f`). La recette Gemini CLI reste « reportée au propriétaire » (l. 552-556). ✔ texte ; ○ Antigravity | plan 5.27 ; `deferred-work.md` l. 552, 570 | **Accepter avec réserve** : A8 |
| F7 | moyen | Divergence de motif | **Relecture à plusieurs lentilles non tenue sur des entrées `high`** (règle CLAUDE.md §8, issue de la rétro de l'epic 9 A6). Plans dont `review: quick` : **5.3, 5.49, 5.51** ✔ ; **5.43** (`high`) : « Relecture `quick` (1 lentille), 6 remarques » ✔ ; **5.32** (`high`) : « quick, edge-case, adversarial » (3 lentilles, pas les quatre) ✔ ; **5.60** (`high`, `done`) : `## Review Triage Log` **vide** (plan l. 72) ✔. En sens inverse, 5.45 (lentille jouée en ligne) et 5.48 (« thorough demandé », quatre lentilles non lancées en sous-agents) cite un crochet qui réécrit chaque appel `Agent` : relecture inline, pas indépendante ✔. 5.3 est tout de même le plan dont le triage a trouvé **1 high**. | frontmatter `review:` des plans ; `## Review Triage Log` | **Fix now** pour 5.43, 5.51, 5.60 (relecture `thorough` à rattraper) ; **accepter** 5.3, 5.49 ; A5 |
| F8 | moyen | Travail reporté | **37 entrées de `deferred-work.md` pour cet epic n'ont ni `status` ni `resolution`** (sur 103) : l. 580-1363, de `deux-rejeux` (590, 594, 598 : dossiers `replay-<n>/` jamais nettoyés, bilan muet) à `grammaire-limitee` (1363 : préchauffage sur le modèle par défaut alors que la requête peut en choisir un autre). Quelques-unes sont des trous de test réels : 1186 (aucun test d'intégration ne prouve que `ModelComposer` passe `view.cut_layers` au garde-fou), 1099 (rien en CI ne prouve que llama.cpp accepte la grammaire des paramètres, seul l'essai ignoré `grammaire_reel` le fait), 743 (le test d'extinction ne prouve le garde-fou des lignes en file que sous une condition), 747 (Windows : `wake` peut attendre jusqu'au délai si le relais prend l'unique instance de tube). ✔ | `deferred-work.md` (liste ci-dessus) | **Defer, à trier** : A6 |
| F9 | moyen | Réconciliation de spec | **CLAUDE.md §9 (structure du dépôt) ne cite pas la crate `/training`**, membre du workspace (`Cargo.toml`) et pivot de la chaîne d'entraînement. L'écart est consigné depuis 5.10 (report du 2026-10-31, « à ajouter ») et n'a pas atterri. ✔ | `grep training CLAUDE.md` sans résultat ; `Cargo.toml` `members` ; `deferred-work.md` (entrée 5.10) | **Fix now** : A7 (le propriétaire applique) |
| F10 | mineur | Tests | **Trois bugs de test du canal en trois tickets** (5.42 fermeture du canal, 5.43 extinction avec relais muets, 5.44 « chaque poignée de main coûte 3,4 s de processeur dans les tests ») : famille « temps réel / ressources » dans `cli/tests/canal_externe.rs` (1 683 lignes, +1 639). 5.43 et 5.42 sont `built`. Le risque d'un test instable subsiste (F8, l. 743, 747, et 1096 `an_autonomous_call_while_another_session_holds_the_lock_is_read_only`). ✔ | `bug-*-plan.md` ; `deferred-work.md` l. 743, 747, 1096 | Defer (A6) |
| F11 | mineur | Duplication | **`docs/entrainement-du-modele.md` : 3 476 lignes, 278,6 Ko, 96 commits** ; `docs/mesure-duree-par-phrase.md` 799 lignes. Le journal des nuits d'entraînement est devenu le document de référence : l'état courant (modèle installé, barres, familles) se lit mal. ✔ | `wc -l` ; `git_evidence.py` | Defer (A2, à inclure dans le ménage) |
| F12 | mineur | Divergence de motif | **Titre `## Review Triage Log` en double** (une fois vide, une fois rempli) dans au moins les plans 5.54 (l. 161 et 163) et 5.56 (l. 152 et 154) : artefact de gabarit, la machine lit la première section et conclut « vide ». ✔ | plans 5.54, 5.56 | Fix now, mineur (A3) |
| F13 | mineur | Spec → implémentation | **5.45 : le rejeu diverge à l'étape 1** à la fin de la recette QGIS (`project.inventory` rejoué voit les couches de résultat), consigné et laissé hors périmètre (plan l. 82) alors que 5.31 (`3492477`) devait fermer cette classe ; 5.50 rapporte ensuite « rejeu identique » (24 étapes) ○. Régression résiduelle non prouvée, ni écartée. ○ | plan 5.45 l. 82 ; plan 5.50 l. 78 | Defer, à revérifier à la prochaine recette |

### B. Points sains vérifiés (« checked and clean »)

| # | Vue | Constat | Source | Disposition |
|---|---|---|---|---|
| S1 | Ordre `after` | **L'ordre déclaré a été tenu pour les tickets de fermeture**, contrairement à l'epic 9 : 5.8 (`160b385`, 2026-10-31 21:27) arrive après 5.30 (`505795f`, 17:09), 5.29 (`b109935`), 5.26 (`eb5f99b`), 5.31 (`3492477`, 20:04), 5.21 (`8bf9947`) ; 5.9 (`bf24d56`, 2026-11-01 09:40) arrive après 5.32 (`0318915`, 2026-11-01 00:08). La leçon A1 de la rétro précédente a donc été appliquée. ✔ | `git log --grep` | Accepter |
| S2 | Ordre d'epic | `tickets.py` signale un **écart d'ordre** (`order_conflict`) : cet epic attend `epic-raster-et-terrain` et `epic-catalogue-etendu-qgis`, qui viennent plus loin dans l'ordre. Déjà assumé dans les Notes de l'epic (2026-11-10) et pour 5.49 (attend 10.28 à 10.31). ✔ | `tickets.py status` ; `epic-agent-et-mcp.md` Notes | Accepter, une fois enregistré |
| S3 | Dépendances | Dépendances ajoutées par l'epic au noyau, à l'IA et à la CLI : `llama-cpp-sys-2`, `num_cpus`, `windows-sys`, `rmcp`, `tokio`, `schemars`, `serde`, `object`, `sha2`, `tiff`, `libm`, `jsonschema`, `csv` ; `training` n'ajoute aucune dépendance (commentaire de `training/Cargo.toml`). Licences non revérifiées ici, `cargo deny check` vert est rapporté par les plans (5.19, 5.51) ○. | `git diff d9de48e HEAD -- */Cargo.toml` | Accepter ○ |
| S4 | Taille | `cli/src/main.rs` est passé de ~2 000 à 15 lignes, `cli/src/lib.rs` (2 034 lignes, tests dès l. 890) en reprend le contenu : déplacement, pas croissance. ✔ | `git_evidence.py` (+2 040 / −2 007) | Accepter |

## Behavior verification

Epic qui change le comportement à l'exécution : le noyau charge un modèle, compose, exécute par le canal, rejoue, expose un serveur MCP.

**Exécuté ici (✔) :** `cargo test --release -p cassini-ai -p cassini --features cassini/gpu` (variables d'environnement données par la consigne, `CARGO_TARGET_DIR=C:\ct-5-57g`, aucun cache supprimé) sur HEAD `381c949` : **code de sortie 0, 315 tests réussis, 0 échec, 15 ignorés** (les essais `*_reel`, qui chargent un vrai GGUF, sont `#[ignore]`). Le compilateur a produit les binaires GPU (Vulkan) sans erreur.

**Non exécuté :** aucun modèle GGUF (consigne), aucun réentraînement, aucune session QGIS, donc **pas** les sondes `probe_end_to_end.py`, `probe_recette.py`, `probe_external.py`. Les scores de recette (17/20 pour Annecy, 14/20 puis 16/15/20 pour le gros projet, durées de première composition) sont des rapports de plans, ○. Passer des tests ne prouve ni la justesse du modèle (essais ignorés) ni le Done when 6 (durée sur le poste du propriétaire).

## Done when — critère par critère

| # | Critère | Preuve rapportée | Verdict |
|---|---|---|---|
| 1 | Demande en français → plan affiché dans le panneau, validé, rejoué à l'identique | 5.3, 5.4, 5.6, 5.9 (`bf24d56`, `{"steps":5,"identical":true}`) ○ | Tenu ○ |
| 2 | L'IA ne calcule rien ; rejeu sans IA identique | 5.9 : rejeu avec `CASSINI_MODELS` vide, `identical: true` (plan 5.9 l. 37-41) ○ | Tenu ○ |
| 3 | Modèle local sans réseau, modèle embarqué compris | 5.9 garde réseau (`inet_sockets`, plan l. 62) ○, 5.51 empreinte au lancement | Tenu ○ |
| 4 | Client MCP tiers ; Claude, GPT, Gemini pilotent la session ; sans IA externe, tout marche | 5.7, 5.24 à 5.29 `done` ; Gemini CLI non terminé (F6), Antigravity ○ | **Tenu avec réserve** (F6) |
| 5 | Question au lieu de deviner | 5.5, 5.15 (≥ 9 sur 12 ambiguës), 5.57 ○ | Tenu ○ |
| 6 | Plan en moins de 30 s dès la deuxième demande, 4 cœurs, sans GPU | 5.19 + 5.22 `done` ; 5.50 : médiane 26,9 s CPU mais première composition 84,8 s (F5) | **Tenu sur la médiane, non sur le gros projet** ○ |

## Previous-retro follow-through

Rétro précédente : `epic-facade-qgis/epic-facade-qgis-retrospective.md` (2026-10-17, verdict `accepted-with-open-items`), epic qui précède celui-ci dans l'ordre des epics (`tickets.py status` sans dossier). Neuf actions, relevées une par une :

| Action de la rétro précédente | Propriétaire | Landed ? | Source |
|---|---|---|---|
| A1 Ne plus construire un ticket de fermeture avant ses `after` | Propriétaire (`bmad-ticket`) | **Oui** : règle écrite dans CLAUDE.md §8 ; ordre tenu pour 5.8 et 5.9 (S1) | `CLAUDE.md` §8 ; `git log` |
| A2 Prouver le rejeu des analyses (`analysis.isochrone`) dans la sonde de bout en bout commitée | Dev | **Oui** : `9d3646f` (2026-10-17) ; `probe_end_to_end.py:146` | ✔ |
| A3 Vérifier `analysis.isochrone` sur un réseau routier réel | Propriétaire puis Dev | **Oui** : `9d3646f` (« isochrone mesurée sur un réseau réel ») | ✔ sujet de commit |
| A4 Découper `core/src/journal.rs` | Dev | **Oui** : `76d08f4` (2026-10-17) ; `canonical.rs`, `paths.rs`, `summary.rs`, `tests.rs`. Mais `journal/mod.rs` fait 2 369 lignes aujourd'hui contre 1 471 alors (croissance de l'epic 2 et du journal chaîné, F2) | ✔ |
| A5 Amender AD-9 (rôle du `layer_id` au rejeu) | Propriétaire / `bmad-architecture` | **Oui** : le contrat décrit le `layer_id` gardé dans le journal et sa liaison au rejeu (architecture l. 224-227, 253) | ✔ lecture |
| A6 Relecture à plusieurs lentilles pour les entrées `high` | Propriétaire | **En partie** : règle dans CLAUDE.md §8 ; appliquée à la plupart des entrées `high`, pas à 5.3, 5.43, 5.49, 5.51, 5.60 (F7) | ✔ |
| A7 Actions R2 et R3 de la rétro de l'epic 2 | Dev | **Oui** : `76d08f4` (« ligne illisible nommée, empreinte des gros résultats, entrées relues, contrôle des chemins du contrat ») | ✔ sujet de commit |
| A8 Reporter F7 et F8 dans `deferred-work.md` | Dev | **Oui** pour F7 (`deferred-work.md` l. 137) ; **aucune preuve trouvée** pour F8 (schéma de durée inclusif) | ✔ / aucune preuve |
| A9 Passer 9.2 à 9.14 de `built` à `done` | Propriétaire | **En partie** : epic 9, 14 `done` sur 16 ; 9.15 et 9.16 restent `built` (créés après la rétro) | ✔ `tickets.py status` |

## Action items

Tous **proposés, non appliqués** ; le propriétaire décide. Les « remédiations » vont à la boucle de dev normale, les « réconciliations de spec » sont à appliquer à la main.

| # | Action | Constats | Propriétaire | Nature |
|---|---|---|---|---|
| A1 | Découper `training/src/families.rs` (19 658 lignes) par thème de famille, sortir les ~9 000 lignes de tests dans `training/tests/`, mêmes sorties et mêmes tirages (le test de parité avec les jeux d'exemples existants garde la preuve). Regarder ensuite `inventories.rs` et `pipeline.py`. Séance courte, sans nouveau ré-entraînement. | F1 | Dev (`bmad-build`, ticket de correction) | Remédiation |
| A2 | Créer un second **ticket de ménage** de l'epic avec `after` = tous les tickets 5.33 à 5.62 (CLAUDE.md §8, ne le construire qu'après), dont : taille de `serve.rs`, `agent_inventory`, `panel.py`, doc d'entraînement (rangement ou journal d'archive). | F2, F11 | Propriétaire (`bmad-ticket`) puis Dev | Leçon de processus |
| A3 | Rattacher les 11 plans orphelins à un ticket (ou créer une entrée 5.58 ou un lot pour le cycle 5.53 à 5.58) ; renseigner `ticket:` ; supprimer le titre de journal en double. | F3, F12 | Propriétaire (`bmad-ticket`) | Remédiation de suivi |
| A4 | Trancher 5.50 : refaire la recette du gros projet avec le modèle installé (base-22-2), consigner le score et les durées sur machine non chargée, puis soit clore avec la réserve dite, soit ouvrir un ticket de correction. Ne pas citer la v2 comme preuve sans rappeler qu'elle a été écrite après la v1. | F5 | Propriétaire | Décision |
| A5 | Rattraper une relecture `thorough` pour 5.43, 5.51 et 5.60 (au minimum) et noter l'écart accepté pour 5.3 et 5.49 ; chercher pourquoi un crochet réécrit les appels `Agent` (5.45, 5.48) et si le sous-agent de relecture est de nouveau lançable. | F7 | Propriétaire / Dev | Leçon de processus |
| A6 | Trier les 37 entrées de `deferred-work.md` sans statut (liste en F8) : fermer, reporter avec raison ou transformer en ticket ; en priorité 1186, 1099, 743, 747. | F8, F10 | Dev | Suivi |
| A7 | Ajouter la crate `/training` à la structure du dépôt de CLAUDE.md §9 (report ouvert depuis 5.10). | F9 | Propriétaire | Réconciliation de spec |
| A8 | Reprendre la recette Gemini CLI quand le quota le permet, ou la déclarer remplacée par la recette Antigravity CLI (5.30) dans `deferred-work.md` et dans le Done when. | F6 | Propriétaire | Décision |
| A9 | Passer les 33 tickets `built` à `done` après décision sur A4 à A8 ; rien n'est écrit par cette rétro. | F4 | Propriétaire (`bmad-ticket`) | Clôture |

## Acceptance verdict

**accepted-with-open-items**, critères **déclarés** (six « Done when » dans `epic-agent-et-mcp.md`).

- Aucun ticket inachevé : `pending_tickets` vide ✔. 28 `done`, 33 `built`.
- Critères 1 à 5 : tenus d'après les plans (○) et les tests exécutés ici (315 réussis, 0 échec) ; critère 4 avec une réserve, la recette Gemini CLI n'a jamais abouti (F6).
- Critère 6 : tenu sur les durées médianes, **non tenu sur la première composition du gros projet** (84,8 s CPU), et 5.50 est sous sa propre barre (14/20 v1, 16 CPU et 15 GPU en v2 écrite après coup) (F5). C'est l'élément qui empêche `accepted` sans réserve.
- Aucun constat « bloquant » : pas de régression de comportement trouvée, pas de dépendance interdite relevée. Restent ouverts : F1 et F2 (taille, ménage), F3 (traçabilité), F5 et F6 (critères), F7 à F9 (relectures, reports, spec). Ce sont des défauts nommés et suivis, pas une livraison incomplète.
- Réserve de portée : plages de diff réduites (593 commits partagés, 5 baselines perdues), pas de `bmad-review` sur les hunks, aucun modèle ni QGIS lancé ; la plupart des chiffres de recette viennent des plans (○).

Décision humaine : aucune pour l'instant ; le propriétaire peut l'emporter sur ce verdict machine.

## Open questions

1. **5.50 :** le propriétaire tient-il la barre de 16/20 pour le gros projet sur la v1 de la recette, ou la v2 écrite après coup suffit-elle ? La réponse change A4 (clore ou rouvrir 5.50).
2. **Gemini :** Antigravity CLI remplace-t-il Gemini CLI dans le critère 4, ou la recette Gemini CLI reste-t-elle due ?
3. **Ménage :** un seul ticket pour `families.rs`, `serve.rs` et la doc d'entraînement, ou un par fichier ? (taille de séance, CLAUDE.md §8.)
4. **Entrées 5.1 à 5.5 :** pourquoi leurs baselines n'existent plus (réécriture d'historique ?). Si c'est voulu, leurs plans sont la seule trace ; faut-il les clore sans diff ?
5. **Sous-agents de relecture bloqués :** le crochet qui réécrit les appels `Agent` (plans 5.45 et 5.48) est-il toujours actif ? Cela décide si A5 est faisable.

## Suivi au 2026-12-01

| Action | État | Source |
|---|---|---|
| A1 découper `families.rs` | Faite : dix-sept modules par thème et dix modules de tests | commit `e2caf98`, `training/src/families/` |
| A2 second ticket de ménage | Fait : 5.63 « Refactor sweep 2 », encore `built` | `tickets.toml` |
| A3 plans orphelins | Faite : `tickets.py status` ne signale plus aucun plan orphelin pour cet epic | `status epic-agent-et-mcp` |
| A4 recette du gros projet avec le modèle installé | **Faite le 2026-12-01** : 17/20 sur la v4 avec `base-24-1`, barre tenue, `prompt_too_long` 0, 5.50 à `done` | `docs/entrainement-du-modele.md`, « Mesure du 2026-12-01 » |
| A5 relecture `thorough` de rattrapage de 5.43, 5.51 et 5.60 | **Faite le 2026-12-01** par relecteurs indépendants (5.43, 5.51 ; 5.60 est la relecture du garde-fou de 10.17) : aucun constat high ; constats medium et low reportés dans `deferred-work.md` (section « relectures thorough de rattrapage ») ; 5.43 et 5.51 à `done` | `deferred-work.md` |
| A6 tri des entrées de `deferred-work.md` sans statut | **Ouverte** | `deferred-work.md` |
| A7 `/training` dans CLAUDE.md §9 | Faite | `CLAUDE.md` §9 |
| A8 recette Gemini CLI | **Réserve acceptée** : la recette Antigravity n'est pas prouvée, donc la recette Gemini n'est pas déclarée remplacée ; reprise quand le quota le permet, déjà reportée | `deferred-work.md` l. 551-553 |

Passés à `done` le 2026-12-01 : tous les tickets `built` sauf 5.43, 5.50, 5.51, 5.60 (actions A4, A5 ouvertes) et 5.63 (non construit). Verdict inchangé.

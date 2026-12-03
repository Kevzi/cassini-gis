---
title: 'Le plan proposé montre sur combien d''objets porte chaque étape'
type: 'feature'
ticket: '14'
created: '2026-12-03'
status: 'built'
baseline_revision: '659524ca3900846753afc6ec54e731f83001bee0'
route: 'full'
route_source: 'auto'
risk: 'medium'
review: 'thorough'
review_source: 'pinned'
lenses_ran: ['quick', 'blind-hunter', 'edge-case-hunter', 'verification-gap', 'intent-alignment']
review_loop_iteration: 0
context:
  - '{project-root}/docs/canal-local.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Un plan faux mais plausible — un tampon posé sur les 14 objets d'une couche alors que la demande nomme un seul lieu — se lit, dans le panneau, comme un plan juste : rien ne dit sur combien d'objets porte chaque étape.

**Approach:** Le noyau, à `plan.propose`, décrit pour chaque étape la couche d'entrée (`layer_id`) d'après l'inventaire déjà lu — nom lisible, nombre d'objets, filtre traversé, nombre retenu quand l'inventaire le prouve — et repère l'étape qui porte sur toute une couche de plus d'un objet alors que la demande cite une de ses valeurs. Il l'ajoute à la réponse sous une clé `scope`, absente quand elle est vide ; l'extension l'affiche sous chaque étape et met l'avertissement dans la carte du plan.

- Decision (2026-12-03, propriétaire, livré en 0.1.7) : pas de compte par QGIS avant l'exécution. Il demanderait un ordre de lecture nouveau, donc une commande ou un paramètre hors du catalogue figé (changement de cap du 2026-11-05, AD-6), et un second aller-retour qui allonge la proposition. Le noyau ne lit que l'inventaire déjà demandé pour composer : aucun ordre de plus, aucun changement du projet (AD-5 : l'extension n'en décide rien).
- Decision (2026-12-03) : le nombre retenu par un filtre n'est donné que s'il est prouvé par l'inventaire brut : filtre `eq`, liste des valeurs du champ complète (au plus `MAX_VALUES`) et aussi longue que le nombre d'objets, donc une valeur par objet : « 1 objet ». Sinon le panneau dit « n objets avant le filtre » et cite le filtre ; il n'avertit pas.
- Decision (2026-12-03) : `scope` n'entre ni dans le plan gardé, ni au journal, ni au rejeu ; `plan.execute` et `command.run` ne changent pas. Le rejeu d'anciens journaux reste identique.
- Decision (2026-12-03) : le noyau rend des faits (nombres, noms, filtre, valeur citée), le panneau les met en phrase en français ou en anglais (comme `left_out`).

## Boundaries & Constraints

**Always:** calcul pur dans le noyau, sur l'inventaire brut déjà lu par `plan.propose` et sur le plan final (après retraduction des identifiants et conversions de points) ; clé absente quand rien n'est à dire, pour qu'une réponse sans couche d'entrée reste celle d'avant ; une valeur citée compte seulement si elle fait au moins 3 caractères, porte une lettre et apparaît dans la demande comme mot entier, sans tenir compte de la casse ; une étape de filtre par attribut (`CommandSpec::attribute_filter`) n'avertit jamais.

**Never:** aucune commande, aucun paramètre, aucun ordre nouveau ; rien au journal ; aucune logique de décision dans l'extension (elle formate seulement) ; aucun refus ni question : l'avertissement ne bloque pas la validation ; aucun vocabulaire hors du civil.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Plan faux | demande « … à moins de 5 km d'Annecy », `analysis.buffer` sur `communes` (14 objets, `nom` liste Annecy) | `{"step":1,"layer":"Communes","features":14,"cited":"Annecy"}` ; panneau : « sur les 14 objets de « Communes » » et avertissement | — |
| Plan juste, compte prouvé | sélection `nom eq Annecy` puis tampon `step:1`, `nom` a autant de valeurs que d'objets | étape 2 : `from_step 1`, `kept 1` ; panneau « sur 1 objet … », sans avertissement | — |
| Plan juste, compte non prouvé | même plan, liste tronquée (14 noms) | étape 2 : filtre et `features 14`, sans `kept` ; « 14 objets avant le filtre » | — |
| Sans inventaire / couche inconnue | compositeur qui ne lit pas l'inventaire, `layer_id` absent de l'inventaire | pas d'élément pour cette étape ; pas de clé si aucun | jamais d'erreur |
| Couche d'un seul objet, ou valeur courte (« U ») | — | aucun avertissement | — |

</frozen-after-approval>

## Code Map

- `core/src/serve/plans.rs` -- `propose` : garder l'inventaire brut lu dans la fermeture (variable à part, sans toucher `Snapshot` que le bug 11 modifie) ; après `let shown = serde_json::to_value(&plan)` ajouter `scope` à `answer`, comme `with_left_out`. Appel par chemin complet `crate::plan_scope::…` (pas de nouvelle ligne `use`, zone touchée par le bug 11).
- `core/src/plan_scope.rs` (nouveau) -- fonction pure `scope(registry, plan, raw_inventory, request) -> Vec<Value>` ; réutilise `plan::parse_reference` (ou le préfixe `step:`), `registry.spec(..).attribute_filter`, `agent_inventory::MAX_VALUES`.
- `core/src/lib.rs` -- `pub mod plan_scope;` entre `plan_completion` et `point` (loin des lignes du bug 11 et du bug 12).
- `core/src/serve/tests.rs` -- tests de canal placés après `under_the_budget_a_plan_carries_no_left_out_key` (vers la ligne 2482), loin des blocs modifiés par les bugs 11 (2759) et 12 (1656–1800).
- `qgis-plugin/cassini_qgis/client.py` -- `scope_of(answer)` filtré, ajouté au payload `PLAN_PROPOSED` comme `left_out`.
- `qgis-plugin/cassini_qgis/agentview.py` -- `proposed(..., scope=None)` ; `scope_text(item, lang)` et `scope_warning(view, lang)`.
- `qgis-plugin/cassini_qgis/thread.py` -- `plan_rows` : le texte de portée dans la case « message » de la ligne (affichée par `_StepRow`).
- `qgis-plugin/cassini_qgis/panel.py` -- passer `payload.get("scope")` ; une note d'avertissement dans la carte du plan, comme `left_out_note`.
- `qgis-plugin/cassini_qgis/texts.py` -- textes fr et en.
- Bug 12 (`fix/noms-et-styles`, `core/src/layer_name.rs`) : non présent sur cette branche ; on reprend sa forme « résultat de l'étape k » et la lecture des noms d'inventaire ; les noms lisibles des couches de résultat arrivent par l'inventaire.

## Tasks & Acceptance

**Execution:**
- [ ] `core/src/plan_scope.rs` -- module pur et ses tests unitaires (matrice ci-dessus) -- la logique vit dans le noyau (AD-5).
- [ ] `core/src/lib.rs`, `core/src/serve/plans.rs` -- brancher `scope` dans `plan.propose` -- réponse additive.
- [ ] `core/src/serve/tests.rs` -- plan faux et plan juste par le canal ; un plan exécuté puis rejoué reste identique ; pas de clé `scope` sans couche d'entrée.
- [ ] `qgis-plugin/cassini_qgis/{client,agentview,thread,panel,texts}.py` et `qgis-plugin/tests/test_{plan_client,agent_view,thread}.py` -- afficher et tester.
- [ ] `core/examples/portee_du_plan.rs`, `qgis-plugin/tests/probe_plan_scope.py` -- sonde sous QGIS réel en deux temps : inventaire réel → portée calculée par le noyau → panneau réel.
- [ ] `docs/canal-local.md` -- documenter la clé `scope`.

**Acceptance Criteria:**
- Given la demande « zones à moins de 5 km d'Annecy » et un tampon sur toute la couche des communes, when le plan est proposé, then la ligne de l'étape dit « sur les 14 objets de « Communes » » et la carte avertit que la demande cite « Annecy ».
- Given le plan juste (sélection puis tampon), when il est proposé, then aucune alerte, et l'étape du tampon dit « sur 1 objet » quand l'inventaire le prouve, sinon « 14 objets avant le filtre ».
- Given d'anciens journaux, when ils sont rejoués, then le résultat est identique (aucun test de rejeu existant ne change).

## Implementation Notes

- 2026-12-03 : implémenté directement par l'agent de construction, lui-même sous-agent de la session du propriétaire (pas de second sous-agent : l'enquête du Code Map était déjà dans son contexte).
- Le noyau lit l'inventaire **brut** (valeurs tronquées à 11 par l'extension) et non la forme apprise, qui ôte `values` au-delà de `MAX_VALUES` : sans cela, une couche de 14 noms n'aurait aucune valeur et la demande ne pourrait jamais être reconnue. Une liste brute de 10 valeurs au plus est complète (`uniqueValues(…, 13)` moins nul et vide).
- Fichiers : `core/src/plan_scope.rs` (nouveau, 6 tests), `core/src/lib.rs`, `core/src/serve/plans.rs` (variable `raw_read` à part, appel par chemin complet), `core/src/serve/tests.rs` (3 tests), `core/examples/portee_du_plan.rs`, `qgis-plugin/cassini_qgis/{client,agentview,thread,panel,texts}.py`, tests Python, `qgis-plugin/tests/probe_plan_scope.py`, `docs/canal-local.md`.
- Surprise à la sonde : le fil du panneau (zone de défilement) écrasait les lignes d'un plan trop haut au lieu de défiler (défaut antérieur, aggravé par la ligne de portée). Corrigé par `_fit_thread` (hauteur minimale du fil selon la largeur), appelé par `_render_thread` et au redimensionnement.
- Espaces insécables dans les guillemets des textes français de portée.
- Sur la branche, `layer_name.rs` (bug 12) n'existe pas : rien n'en est importé ; la forme « résultat de l'étape k » est la même, et les noms lisibles des couches de résultat arrivent par l'inventaire après fusion.

## Plan Change Log

## Review Triage Log

Passe 1 (2026-12-03), lentilles quick, blind-hunter, edge-case-hunter, verification-gap, intent-alignment. Bilan : high 0, medium 5, low 9, false 3, maybe-false 0 ; 9 corrigés, 6 différés, le reste rejeté.

| Constat | Verdict | Route | Preuve / action |
|---|---|---|---|
| Faux avertissement quand une valeur est commune à tous les objets (gares toutes « Annecy ») | medium | patch | `cited_value` ne lit plus qu'un champ à plusieurs valeurs ; test `a_value_shared_by_every_object…` |
| Une sélection posée sur `step:k` disait son propre filtre comme déjà appliqué | medium | patch | le filtre de la chaîne seul compte ; même test |
| Une étape de filtre aux paramètres non textes pouvait avertir | low | patch | exclusion par `spec.attribute_filter` ; même test |
| L'avertissement restait affiché pendant et après l'exécution | medium | patch | `panel.py` : seulement en phase `PROPOSED` |
| « Parmi les 1 objet » pour une couche d'un objet | low | patch | `scope_text` : moins de 2 objets, phrase sans compte ; test ajouté |
| Compte de la couche de départ lu comme celui du résultat (`scope_step_from`) | low | patch | texte « (… au départ) » |
| `_fit_thread` : retour anticipé sans remise à zéro, barre comptée même sans défilement | low | patch | remise à 0 ; largeur de la barre retirée seulement si le fil déborde |
| Portée non testée avec des identifiants courts retraduits | medium | patch | test `the_scope_is_computed_on_the_plan_translated_back_to_qgis_ids` |
| Câblage du panneau vérifié par une sonde sans assertion | medium | patch | assertions et code de sortie dans `probe_plan_scope.py` (SONDE RÉUSSIE) |
| Test « sans couche connue » mal nommé | low | patch | renommé `a_plan_without_a_layer_id_carries_no_scope_key` (le cas couche inconnue est au test unitaire) |
| Contrat incomplet dans `canal-local.md` (bornes, limites, troncature) | low | patch | paragraphe des limites ajouté |
| Valeur citée hors des 11 valeurs listées : aucun avertissement | low | defer | limite assumée par la décision « inventaire seul » ; documentée |
| Accents, trait d'union, mots courants (« Est », « Gare ») : faux négatifs ou positifs | low | defer | à régler avec un retour d'usage ; l'avertissement ne bloque pas |
| Chaîne sans filtre (reprojection de toute la couche puis tampon) non signalée | low | defer | la décision retient l'entrée directe ; l'étape 1 de cette chaîne avertit déjà |
| Mauvaise valeur de filtre (Annemasse pour Annecy) non signalée | low | defer | hors de l'intention (portée, pas filtre) |
| Avertissement non annoncé au lecteur d'écran | low | defer | à faire avec la passe d'accessibilité du panneau |
| Formatage dupliqué avec `layer_name.rs` (bug 12) après fusion | low | defer | à mettre en commun une fois les trois branches fusionnées |
| Avertissement sur des commandes qui ne travaillent pas les objets (style, description) | false | reject | une étape de style ou de reprojection de toute la couche, quand la demande cite une valeur, mérite la vérification ; non bloquant |
| Référence « ticket 14 du backlog » vue comme privée | false | reject | c'est l'entrée 14 du backlog de ce dépôt public (`_bmad-output/backlog/`) |
| Exemple `portee_du_plan` peu robuste, doublons de `step`, test aux branches conditionnelles | low | reject | outil de sonde et tolérances sans effet en usage ; corriger ajouterait des gardes |

Les différés ne sont pas ajoutés à `deferred-work.md` : la branche du bug 11, fusionnée dans la même 0.1.7, y ajoute aussi en fin de fichier (conflit garanti) ; ils sont listés ici.

## Design Notes

Forme d'un élément (toutes les clés sauf `step` facultatives) :

```json
{"step": 2, "layer": "Communes", "features": 14, "from_step": 1,
 "filter": {"field": "nom", "operator": "eq", "value": "Annecy"}, "kept": 1, "cited": "Annecy"}
```

`layer`/`features` : la couche de l'utilisateur à la racine de l'entrée et son nombre d'objets ; `from_step` : l'entrée est `step:k` ; `filter` : le filtre de l'étape elle-même ou du plus proche filtre de la chaîne `step:` ; `kept` : objets retenus, s'il est prouvé ; `cited` : seulement pour une entrée directe, non filtrée, de plus d'un objet.

## Verification

**Commands:**
- `CARGO_TARGET_DIR=~/ct-linux cargo test -p cassini-core` -- vert
- `CARGO_TARGET_DIR=~/ct-linux cargo clippy -p cassini-core --all-targets -- -D warnings` et `cargo fmt --check` -- propres
- `python3 -m unittest discover -s qgis-plugin/tests` et `python3 -I qgis-plugin/tests/check_extension.py` -- verts
- sonde `probe_plan_scope.py` sous QGIS 3.44.15 (`QT_QPA_PLATFORM=windows`) -- textes du panneau pour les deux plans, captures regardées

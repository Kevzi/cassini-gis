---
title: "La chaîne d'entraînement accepte l'ouverture d'un GeoTIFF listé et apprend la durée d'un trajet comme un plus court chemin"
type: 'bugfix'
ticket: '19'
created: '2026-12-04'
status: 'built'
baseline_revision: '07d4fb2185d2be3c5eb6d272fade918f765cb74c'
route: 'full'
route_source: 'auto'
risk: 'medium'
review: 'quick'
review_source: 'pinned'
lenses_ran: ['quick']
review_loop_iteration: 0
context: []
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** La vérification d'un exemple (`validate`) écarte tout `layer.add` qui ouvre en `raster` un fichier listé dans `unloaded_files`. La famille `refus_fonction_absente` apprend à refuser la durée d'un trajet, que `network.shortest_path` rend. Le test qui doit repérer un refus devenu faux ne compare que des mots-clés anglais aux identifiants, et ne le voit pas.

**Approach:** `validate` accepte un `raster` listé non ouvert pour `layer.add`, comme pour `data.convert_raster`. La branche de durée de `refus_fonction_absente` et `NO_TRAVEL_TIME` disparaissent ; `plus_court_chemin` reçoit des tournures qui demandent une durée et attendent le même plan. Le contrôle des refus confronte aussi chaque refus à des mots français cherchés dans la description française des commandes, et nomme la commande trouvée.

## Boundaries & Constraints

**Always:** le tirage de `refus_fonction_absente` garde ses 14 issues : la branche 4 retombe sur une autre, comme la 2 retombe sur la 1. Le jeu graine 1 reste reproductible (deux régénérations identiques), aucune famille vide. Les autres règles de `validate` ne changent pas.

**Never:** rien dans le noyau, l'extension, le prompt ni le modèle installé. Pas de famille « ouvrir un fichier listé » (point 13 de la liste du propriétaire). Les autres refus ne changent pas de texte ni d'exemples.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| GeoTIFF listé | `unloaded_files` = `donnees/mnt_nord.tif` (raster), plan `layer.add {raster: donnees/mnt_nord.tif}` | accepté | aucune |
| GeoTIFF inventé | plan `layer.add {raster: autre.tif}`, absent des fichiers listés et des rasters ouverts | refusé, « raster absent » | motif d'écart |
| Fichier vecteur listé en `raster` | `layer.add {raster: x.gpkg}`, `x.gpkg` listé `vector` | refusé | motif d'écart |
| Autre commande sur fichier listé | `terrain.slope {dem: donnees/mnt_nord.tif}`, listé mais non ouvert | refusé, comme aujourd'hui | motif d'écart |
| Durée demandée | « Combien de temps faut-il en voiture pour aller de A à B » avec réseau et deux points | `network.shortest_path` (même plan que la famille) | aucune |

</frozen-after-approval>

## Code Map

- `training/src/lib.rs` -- `validate` (l. 67-170) : `raster_files` (l. 114) sert déjà l'exception de `data.convert_raster` (l. 137) ; y ajouter `layer.add`. Tests du module (l. ~800-830, modèle : l'assertion « raster absent » l. 820).
- `training/src/families/refusals.rs` -- `refus_fonction_absente` (l. 417) : tirage `match 1 + rng.below(14) { 2 => 1, n => n }` (l. 428) ; branche 4 (l. 491-526) à retirer, 4 retombant sur une branche qui ne demande pas de MNT (`of` est calculé après) ; commentaire l. 425-427 à compléter ; `NO_TRAVEL_TIME` (l. 391) et doc l. 411 à retirer.
- `training/src/families/guards.rs` -- `KNOWN_REFUSALS` (l. 28) et `ABSENT_FUNCTIONS` (l. 69) : retirer `NO_TRAVEL_TIME`. Ajouter à chaque entrée de `ABSENT_FUNCTIONS` des mots français (minuscules, accents permis) absents de toute description française du registre ; un mot qui y figure légitimement (« ne modifie pas… ») est remplacé par un plus précis.
- `training/src/families/tests/refusals_and_conversions.rs` -- `what_is_refused_as_absent_is_absent_from_the_registry` (l. 4) : ajouter la boucle sur les descriptions françaises (`spec.description_fr`, `core/src/registry/spec.rs`), message qui nomme la commande.
- `training/src/families/analysis.rs` -- `plus_court_chemin` (l. 274) : `match rng.below(7)` reçoit 2 ou 3 tournures de durée (« Combien de temps faut-il {words} pour aller de {a} à {z}{via} », « En combien de temps relie-t-on {a} et {z} {words}{via} » en question, « Calcule la durée du trajet {words} entre {a} et {z}{via} »), même `expected`.
- `docs/entrainement-du-modele.md` -- l. 187 (`refus_fonction_absente`) : retirer « durée d'un trajet » ; ligne de `plus_court_chemin` : citer les tournures de durée.

## Tasks & Acceptance

**Execution:**
- [ ] `training/src/lib.rs` -- `layer.add` accepte un `raster` de `raster_files` ; tests des quatre premières lignes de la matrice -- critère 1.
- [ ] `training/src/families/guards.rs` et `training/src/families/tests/refusals_and_conversions.rs` -- mots français et contrôle sur les descriptions, d'abord seuls, pour constater qu'il échoue sur `NO_TRAVEL_TIME` en nommant `network.shortest_path` (le noter dans Implementation Notes) -- critère 3.
- [ ] `training/src/families/refusals.rs` et `guards.rs` -- retirer la branche 4 et `NO_TRAVEL_TIME` ; le test du contrôle passe -- critère 2.
- [ ] `training/src/families/analysis.rs` -- tournures de durée dans `plus_court_chemin` ; test : sur 500 exemples de la famille, au moins une tournure de durée, toutes en `network.shortest_path` ; aucun exemple de `refus_fonction_absente` sur 1500 ne contient « durée » ni « combien de temps » avec un refus -- critère 2.
- [ ] `docs/entrainement-du-modele.md` -- lignes des deux familles.

**Acceptance Criteria:**
- Given la commande de régénération du jeu (graine 1, 8 600 exemples), when elle tourne deux fois, then les fichiers sont identiques et le résumé ne montre aucune famille vide.
- Given les suites `cassini-training` et `cassini-ai` sans modèle, when elles tournent, then elles sont vertes, et les tests neufs des critères 1 à 3 échouent sur `07d4fb2`.

## Implementation Notes

- Contrôle des refus posé seul, avant le retrait : `what_is_refused_as_absent_is_absent_from_the_registry` échoue sur « le refus « Aucune commande du catalogue ne calcule la durée d'un trajet entre deux points. » est contredit par network.shortest_path, dont la description dit « durée » » (critère 3 constaté).
- `ABSENT_FUNCTIONS` devient des triplets (refus, mots-clés des identifiants, mots français). « catégorie » seul est dans `analysis.statistics_by_category` et « étiquette » seul dans `layout.export_pdf` (carroyage) : remplacés par « catégorisé », « couleur par catégorie » et « étiquetage », « étiquettes sur ». « jpeg » n'est pas retenu (« jpeg 2000 » dans `data.convert_raster`).
- La branche 4 de `refus_fonction_absente` retombe sur la 3 (export en image, sans MNT).
- `plus_court_chemin` : `rng.below(7)` devient `rng.below(10)`, trois tournures de durée (6, 7, 8).
- `docs/entrainement-du-modele.md` n'avait pas de ligne `plus_court_chemin` : ajoutée sous `refus_fonction_absente`, dont la ligne perd aussi le « plus court chemin » resté depuis le ticket 13.

## Plan Change Log

## Review Triage Log

Relecture `quick`, 2026-12-04. Verdicts : 1 medium, 4 low, 0 false.

- medium, patch — `layer.add` acceptait tout raster listé, `.asc` compris, alors que son `raster` n'ouvre qu'un GeoTIFF (`core/src/commands/layer_add.rs`) : un exemple aurait appris à ouvrir un `.asc` sans `data.convert_raster`. Le chemin doit finir par une extension de `RASTER_EXTENSIONS`, avec une ligne de test.
- low, patch — la doc de `presque_refus` présentait encore la durée d'un trajet comme une fonction absente : reformulée.
- low, patch — la ligne `refus_fonction_absente` de la doc disait « une fois sur trois » pour un tirage `chance(1, 2)` : « une fois sur deux ».
- low, reject — les mots français de `NO_GEOCODING` et `NO_LABELS` attrapent peu de cas : « adresse » et « étiquette » figurent légitimement dans `geocode.ban` et `layout.export_pdf`, des mots plus larges rendraient le test faux. Le critère 3 est tenu (chaque refus a ses mots, le contrôle nomme la commande) ; la limite est notée ici.
- low, reject — la branche 4 retombant sur la 3, `NO_IMAGE_EXPORT` sort deux fois plus que les autres refus, comme `NO_GEOCODING` depuis la branche 2 : c'est la règle des issues gardées (Boundaries, « Always »), tout autre repli double une autre branche.


## Verification

**Commands:**
- `cargo test -p cassini-training -p cassini-ai --locked` -- expected : vert (le test d'empreinte `fingerprints_are_checked_when_declared_and_refuse_a_changed_file` est instable en suite complète, connu et reporté).
- `cargo clippy -p cassini-training -p cassini-ai --all-targets --locked -- -D warnings`, `cargo fmt --all --check` -- expected : propres.
- La commande de régénération de `docs/entrainement-du-modele.md`, deux fois vers deux fichiers du bloc-notes, puis `cmp` -- expected : identiques.

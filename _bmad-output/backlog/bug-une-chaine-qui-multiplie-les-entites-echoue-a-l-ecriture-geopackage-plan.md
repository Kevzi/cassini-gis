---
title: "Les couches intermédiaires d'une chaîne perdent un fid dupliqué avant l'étape suivante"
type: 'bugfix'
ticket: '21'
created: '2026-12-04'
status: 'built'
baseline_revision: '3a4ca43f4aded3751bd1fa6f4591ec152f0e2b94'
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

**Problem:** Une étape qui coupe une entité d'une couche GeoPackage en plusieurs (`native:splitwithlines`, `native:intersection`) laisse dans sa sortie temporaire un champ `fid` aux valeurs répétées ; l'étape suivante, qui écrit le `.gpkg` final, échoue sur « UNIQUE constraint failed: fid ». `network.prepare` et `analysis.intersect` avec retour au système de la couche sont touchés.

**Approach:** Entre deux étapes d'une chaîne, quand la couche temporaire porte un champ `fid` (nom comparé sans la casse) dont les valeurs se répètent, ce champ est retiré de cette couche temporaire avant de la passer à l'étape suivante. Un `fid` aux valeurs uniques reste tel quel.

## Boundaries & Constraints

**Always:** seules les couches temporaires de la chaîne sont touchées, jamais la couche de l'utilisateur ni la sortie finale déjà écrite. Accès à `qgis.core` par le seul `QgisBackend` ; le faux backend des tests suit. Messages et commentaires en français, code en anglais.

**Never:** rien dans le noyau, le catalogue, le journal, le rejeu ni la version des chaînes (`chain_version`). Pas de garde propre à une commande : la règle vaut pour toute chaîne. Pas d'import direct de PyQt5/PyQt6.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Découpe d'un réseau GeoPackage | sortie temporaire de la découpe : `fid` 1, 1, 2, 2 | `fid` retiré avant l'étape suivante ; le `.gpkg` final s'écrit | aucune |
| `fid` uniques | sortie temporaire : `fid` 1, 2, 3 | champ gardé, couche inchangée | aucune |
| Pas de `fid` | couche sans ce champ (Shapefile, mémoire) | inchangée | aucune |
| Casse | champ `FID` répété | retiré | aucune |
| Dernière étape | chaîne d'une seule étape | rien à faire (pas d'étape suivante) | aucune |

</frozen-after-approval>

## Code Map

- `qgis-plugin/cassini_qgis/analysis.py` -- `ProcessingGesture._advance` (l. ~2571) : reçoit `temporary` de `backend.temporary_layer(...)` puis lance l'étape suivante ; y appeler une méthode du backend, par ex. `backend.drop_repeated_fid(temporary)`, avant le garde `empty`. `QgisBackend` (l. ~1718) : l'implémenter (lecture des valeurs du champ, `dataProvider().deleteAttributes([index])` puis `updateFields()` sur la couche temporaire). Le faux backend des tests est dans `qgis-plugin/tests/test_analysis.py` ou un module commun de `qgis-plugin/tests` (chercher `def temporary_layer`).
- `qgis-plugin/tests/test_analysis.py` -- tests sans QGIS du geste : la chaîne appelle la méthode sur chaque couche intermédiaire, jamais sur la couche d'entrée ni la sortie finale ; un test du choix (répété → retiré, unique → gardé, absent → rien, casse) si la logique de décision est écrite hors de `qgis.core` (fonction pure sur la liste des noms et des valeurs).
- `qgis-plugin/tests/probe_prepare.py` -- modèle de sonde sous le vrai QGIS (lancement par `python-qgis-ltr.bat`, l. 1-20). Nouvelle sonde `qgis-plugin/tests/probe_repeated_fid.py` : réseau de deux lignes croisées et zones écrits en `.gpkg` dans un dossier temporaire, puis `ProcessingGesture(ALGORITHMS["network.prepare"])` et `ALGORITHMS["analysis.intersect"]` (avec `work_epsg` différent du système de la couche pour forcer le retour) : sortie écrite, chargée, nombre d'entités attendu. Les `fid` uniques d'une `analysis.buffer` restent présents.
- Lancement de la sonde depuis WSL : `powershell.exe -NoProfile -Command '& "C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat" "<chemin Windows de la sonde>"'`. Les algorithmes `processing` demandent `sys.path` vers `C:\Program Files\QGIS 3.44.15\apps\qgis-ltr\python\plugins` (voir comment `probe_prepare.py` les charge).
- `qgis-plugin/tests/check_extension.py` -- garde statique (imports interdits, taille) : à garder vert.

## Tasks & Acceptance

**Execution:**
- [x] `qgis-plugin/cassini_qgis/analysis.py` -- règle de décision (fonction pure) et méthode du `QgisBackend` ; appel dans `_advance` -- critères 1 à 3.
- [x] faux backend et `qgis-plugin/tests/test_analysis.py` -- tests de la matrice ; constater qu'ils échouent avant la correction -- critère 4.
- [x] `qgis-plugin/tests/probe_repeated_fid.py` -- sonde sous QGIS 3.44, jouée ; noter son résultat dans Implementation Notes -- critères 1, 2, 4.
- [x] `qgis-plugin/README.md` ou la liste des sondes, s'il en tient une -- citer la sonde.

**Acceptance Criteria:**
- Given les tests sans QGIS de l'extension, when ils tournent, then ils sont verts, et les tests neufs échouent sur la base.
- Given la sonde sous QGIS 3.44.15, when elle tourne, then `network.prepare` et `analysis.intersect` sur GeoPackage aboutissent, avant la correction elles échouent sur « UNIQUE constraint failed ».

## Implementation Notes

- Règle pure `analysis.fid_to_drop(names, values_of)` : champ `fid` (sans la casse) retiré si une valeur non nulle
  s'y répète ; les valeurs ne sont lues que si le champ existe. Un `fid` nul n'est pas compté (numéroté à
  l'écriture). `QgisBackend.drop_repeated_fid(layer)` lit le seul champ sans géométrie
  (`Qgis.FeatureRequestFlag.NoGeometry`), puis `dataProvider().deleteAttributes` et `updateFields` ; appelé dans
  `ProcessingGesture._advance` sur la couche temporaire, avant la garde `empty`. Rien dans le noyau ni le catalogue,
  `chain_version` inchangée.
- Après relecture : `null_to_none` ramène un QVariant nul (PyQt5) à None avant `fid_to_drop` ; un `fid` répété
  dont le retrait est refusé fait rendre None au fond, et `_advance` lève `analysis.failed` avec un message clair.
  Les deux `analysis.intersect` de la sonde sont étiquetés « non-régression » (chaîne d'une étape).
- Tests sans QGIS : classe `RepeatedFidTest` de `tests/test_analysis.py` (8 tests) ; sur la base, 5 erreurs et
  2 échecs ; après la correction, 1270 tests verts, `check_extension.py` propre.
- Sonde `tests/probe_repeated_fid.py` jouée sous QGIS 3.44.15, le 2026-12-04 : `RÉSULTAT : OK`. Avec
  `--sans-correction` (même sonde, retrait neutralisé) : les deux `network.prepare` échouent sur
  « UNIQUE constraint failed: 1-network.fid » (`analysis.failed`), comme le bogue.
- Écart au plan : `analysis.intersect` est une chaîne d'une seule étape (pas de `work_crs`, `work_epsg` ignoré) ;
  `native:intersection` écrit directement le `.gpkg` final et aboutit **même sans la correction** (3 entités, dont
  deux de `fid` 1). Le critère « intersect échoue avant la correction » n'est donc pas reproduit dans l'extension ;
  si un cas d'intersection échoue ailleurs, il passe par un autre chemin que ce geste.

## Plan Change Log

- 2026-12-04, relecture `thorough` (intent-alignment, blind-hunter, edge-case-hunter) : l'Intent cite `analysis.intersect` « avec retour au système de la couche » comme touchée. Dans l'extension, `analysis.intersect` est une chaîne d'une seule étape, sans retour : `_advance` ne la voit jamais, et son écriture directe du `.gpkg` réussit déjà (sonde, avec et sans correction). La reproduction du ticket (étape 4) enchaînait à la main une reprojection que l'extension ne fait pas. Le propriétaire ayant délégué ces décisions (2026-12-04), le critère 2 du ticket est rempli par sa branche « aucun changement nécessaire » : preuve dans la sonde, qui garde l'intersection comme contrôle de non-régression. Rien n'est re-dérivé ; KEEP : la règle générique dans `_advance`, la sonde avec `--sans-correction`.

## Review Triage Log

Relecture `thorough`, 2026-12-04 (blind-hunter, edge-case-hunter, verification-gap, intent-alignment). Verdicts : 2 medium, 9 low, 3 false.

- medium, patch — un `fid` NULL arrive de QGIS 3.44 en QVariant NULL, pas en `None` : compté comme valeur, voire `TypeError` dans le `set`, et une chaîne qui marchait échouerait. Ramené à `None` avant la règle, avec un test.
- medium, patch — une suppression refusée (`deleteAttributes`) passait sous silence et la chaîne retombait sur « UNIQUE constraint failed » : erreur claire du geste, avec un test.
- low, patch — la sonde et le README présentaient l'intersection comme confirmée par le correctif : présentée comme contrôle de non-régression d'une chaîne d'une étape (Plan Change Log).
- low, reject — une exception de `drop_repeated_fid` ferait échouer la chaîne : hors du cas NULL corrigé, la lecture d'un attribut d'une couche mémoire n'échoue pas ; aucun cas montré.
- false — deux champs `fid` et `FID` répétés dans une même couche : QGIS et le GeoPackage refusent deux noms de champ qui ne diffèrent que par la casse.
- low, reject — une étape suivante qui viserait un champ `fid` : le champ n'est retiré que s'il se répète, ce qui n'arrive qu'après une découpe ; seule `network.prepare` en a une, et ses étapes suivantes ne prennent aucun champ.
- low, reject — lecture complète de chaque couche intermédiaire : un seul attribut, sans géométrie, sur une couche en mémoire ; coût négligeable devant l'algorithme de l'étape.
- false — la couche résolue pourrait être une couche du projet : `temporary_layer` lit la sortie dans le magasin temporaire du contexte de la tâche, jamais dans le projet.
- low, reject — un `fid` répété dans la couche d'entrée de l'utilisateur (CSV, GeoJSON) : préexistant, hors de la cause du ticket ; aucune chaîne ne l'a montré.
- false — `test_a_one_step_chain_checks_nothing` passe sur la base : c'est un test de garde (rien n'est fait sans étape suivante), pas un test du défaut ; les autres échouent sur la base.
- low, reject — le lien vers l'entité source est perdu quand `fid` est retiré : le `fid` d'une couche intermédiaire ne survit pas à l'écriture GeoPackage (renuméroté), il n'était déjà pas un lien.
- low, reject — sonde : dossiers temporaires laissés et fin sur délai muette ; outil manuel, sans effet sur le produit.
- low, defer — la méthode réelle n'est vérifiée que par la sonde manuelle (verification-gap) : règle du dépôt pour le code qui demande `qgis.core`.
- low, defer — aucun `fid` NULL dans les données de la sonde (verification-gap).


## Verification

**Commands:**
- `python3 -I qgis-plugin/tests/check_extension.py` et `python3 -I -m unittest discover -s qgis-plugin/tests` -- expected : verts.
- La sonde `probe_repeated_fid.py` sous QGIS 3.44.15 -- expected : succès, sorties chargées.

# Entraînement du modèle de composition : journal des séances

Suite de [entrainement-du-modele.md](entrainement-du-modele.md), qui garde l'état courant du
modèle installé, le jeu d'exemples, les tâches et les mesures. Ce fichier range, dans
l'ordre où elles ont eu lieu, les séances continues et les nuits d'expérience du ticket
5.54 au ticket 10.17 (texte déplacé sans réécriture).

## Ajustement continu (ticket 5.54, lot 1, 2026-11-11)

Un entraînement de zéro dure plusieurs heures sur 8 600 exemples, alors que le modèle installé
ne rate que quelques familles. La même commande peut **repartir de l'adaptateur LoRA** d'un
entraînement précédent (le **parent**, un dossier de sortie de `pipeline.py`, jamais modifié) et
ne voir que les familles à corriger, mêlées d'un rappel de tout le reste :

```
uv run --project training/entrainement python training/entrainement/pipeline.py \
  --sortie ~/cassini-entrainement/ajuste-continu-5-54-1 \
  --depuis ~/cassini-entrainement/ajuste-apres-5-49-b --familles export_pdf_format,refus
```

- **Jeu de la séance** : 3 000 exemples par défaut (`--exemples`, décision D2), dont une part de
  **rappel** d'au moins 0,4 (`--part-rappel`, 0,4 par défaut et au plus bas, D3), arrondie
  au-dessus : 1 200 exemples, les premiers du jeu graine 1 (toutes familles ; le générateur est
  déterministe, ses premiers exemples ne dépendent pas du compte demandé ; stratifié depuis la
  séance 2, voir « Séance 2 (5.54) » plus bas), tirés avec une marge
  de 60 puis coupés au compte une fois les trop longs écartés, puis 1 800 exemples **ciblés**,
  graine 3, tirés par `cassini-training --familles a,b` parmi les seules familles nommées (même
  tirage pondéré, restreint à leurs poids). Le jeu ciblé ne dépasse pas `FOCUS_COUNT` (1 800), ni
  le rappel tiré `DEFAULT_COUNT` (8 600) : refus avant le GPU. Un jeu engendré plus court que
  demandé arrête la chaîne. Le générateur refuse aussi d'écrire un jeu ciblé qui reprend une
  phrase de barre (code 3, identifiant nommé : module `training/src/barres.rs`, la même
  normalisation que `recouvrement.rs`). Une demande ciblée déjà vue (même prompt dans le rappel
  ou plus haut dans le jeu ciblé, quelle que soit la réponse) est retirée et comptée ; la part du
  rappel se compte sur le jeu final, et la chaîne s'arrête si elle tombe sous 0,4. Le rapport
  l'écrit (`donnees.seance`).
- **Validation** : celle d'un entraînement de zéro, graine 2, 300 exemples, moins les prompts vus
  à l'entraînement ; le score reste comparable au parent.
- **Entraînement** : taux d'apprentissage 5e-5 (au lieu de 2e-4), une seule graine
  (`--graine-torch`), mêmes rang, alpha, modules et chemin d'Unsloth. L'adaptateur est posé par
  `get_peft_model` comme pour un entraînement de zéro, puis reçoit les poids du parent
  (`set_peft_model_state_dict`) ; une clé inattendue ou un paramètre LoRA resté à son
  initialisation arrête la chaîne. L'empreinte du fichier est revérifiée juste avant sa lecture,
  et chaque matrice `lora_B` chargée doit égaler celle du parent. La suite (GGUF, fusion, score,
  essai) ne change pas.
- **Lignée** (`lignee` du rapport) : une liste de maillons ; le maillon 1 est un entraînement de
  zéro (`depart: "base"`). Chaque maillon porte le commit de Cassini, la graine torch, l'empreinte
  SHA-256 de l'`adapter_model.safetensors` produit et, à partir du 2e, l'empreinte de
  l'adaptateur de départ (`depart`), les familles et la part de rappel. Un parent d'avant 5.54
  (sans `lignee`, comme `ajuste-apres-5-49-b`) est le maillon 1, reconstruit depuis son rapport
  (`reconstruit: true`). Le rapport porte aussi `depart` et `depuis` (le dossier du parent).

**Gardes**, toutes avant le GPU et avant de toucher au dossier de sortie (code 1, message clair) :
parent incomplet ou illisible (le fichier est nommé), essai court (`pas_max`) ou entraînement
sans score de validation ; lignée mal formée (maillon 1 parti de la base, chaque suivant de
l'adaptateur du précédent, empreintes de 64 chiffres hexadécimaux) ; autre base ou autre révision (rapport, ou
`base_model_name_or_path` de `adapter_config.json`, où Hugging Face écrit la révision) ; autres
modules, rang ou alpha (rapport et `adapter_config.json`), autres `lora_dropout`, `bias`,
`use_dora`, `use_rslora` ou `modules_to_save` ; adaptateur de domaine ; poids
substitués (l'empreinte de l'`adapter_model.safetensors` diffère du dernier maillon du rapport) :
« chaîne coupée ». Famille inconnue ou nommée deux fois (refusée avec la liste des noms connus ;
le générateur la refuse aussi, en code 2) ; `--part-rappel` sous 0,4 ; `--familles` ou
`--part-rappel` sans `--depuis` ; `--depuis` avec `--exemples-externes` (l'adaptateur de domaine
reste hors de la chaîne) ; `--reprendre` avec un autre parent, d'autres familles (l'ordre ne
compte pas), une autre part de rappel ou un autre nombre d'exemples que l'entraînement commencé ;
en reprise, le maillon garde le commit enregistré.

**Règle des trois maillons.** Une chaîne compte au plus trois maillons : l'entraînement de zéro
et deux séances. Un parent qui en a déjà trois est refusé : **recalage**, c'est-à-dire un
entraînement de zéro sur le jeu complet (8 600 exemples), qui intègre les familles corrigées et
redevient le maillon 1. Chaque séance dérive un peu ; le recalage borne la dérive.

**Le juge** de chaque maillon est la barre de non-oubli (`entrainement-du-modele.md`, « Barre de non-oubli ») : `non_oubli.py`, contre les
relevés de référence du modèle installé (`~/cassini-entrainement/reference-non-oubli/` : essais
GPU, recettes d'Annecy et du gros projet). Le script de nuit
`~/cassini-entrainement/nuit-5-54.sh <familles>` (hors dépôt) enchaîne les gardes du GPU, une
séance depuis `ajuste-apres-5-49-b` (graine 1, 3 000 exemples, rappel 0,4), la copie dans
`cassini-modeles/ajuste-continu-5-54-1` (non installé), les essais GPU, la recette d'Annecy, puis
`non_oubli.py`, et écrit le verdict dans `nuit-5-54.etat`. Il n'installe rien.

**Familles refusées au jeu ciblé** (`FOCUS_EXCLUDED`, `training/src/lib.rs`). Le jeu complet de la
graine 1 ne copie aucune phrase de barre (`training/tests/recouvrement.rs`), mais une famille tirée
seule bien plus souvent qu'au jeu complet parcourt davantage ses tournures. Le test tire donc
chaque famille seule, à la graine 3, jusqu'à 1 800 exemples, et la soumet aux mêmes contrôles. Le
premier relevé (2026-11-11) en trouve cinq qui engendrent une phrase de barre à un nombre ou une
commune près : `filtre_numerique`, `pente`, `reprojection_couche`, `retrait_couche`,
`carroyage_mgrs`. Le générateur (et la chaîne, avant le GPU) les refuse au jeu ciblé tant que
leurs tournures ne sont pas reprises ; le test tient la liste exacte, dans les deux sens. Depuis le
lot 2, la liste est vide (voir plus bas).

Lot 1 (ce ticket) : la mécanique et le script, écrits, non lancés. Le contenu du jeu de la
première séance (familles neuves ou renforcées) est le lot 2 ; la première vraie séance l'attend
(D4). L'essai court `--depuis … --familles … --pas-max 2`, qui vérifie sur le GPU que le GGUF
fusionné se charge dans le noyau et que le rapport porte deux maillons, attend l'accord du
propriétaire.

## Familles de la première séance continue (5.54, lot 2, 2026-11-11)

Le contenu du jeu ciblé de la première séance : les leçons de la remesure (« Seuils au niveau du
modèle installé » de `entrainement-du-modele.md`) deviennent des familles, et les cinq familles refusées au jeu ciblé
sont réparées.

**Réparations.** Chaque famille de `FOCUS_EXCLUDED`, tirée seule à la graine 3 jusqu'à 1 800
exemples, rendait une phrase de barre à un nombre ou une commune près. La phrase **engendrée** a été
regardée (jamais celle de la barre), et sa tournure reprise, sans tirage de plus : « Montre-moi sur
la carte les … de plus de N m² » (`filtre_numerique`), « … calculées en degrés » après
« donne-moi les pentes » (`pente`), « Fais passer la couche des … en … » (`reprojection_couche`),
« Enlève-moi les … de la carte » (`retrait_couche`), « Sors-moi la carte en PDF » devant un
carroyage MGRS (`carroyage_mgrs`). `FOCUS_EXCLUDED` est alors vide (`pub const FOCUS_EXCLUDED: &[&str] =
&[];`, la forme que lit `pipeline.py`) ; la garde par famille de `recouvrement.rs` reste le contrôle
des familles futures. Avec la recette v3 du gros projet (5.58), `redemande` y est entrée un temps
(elle emballait une famille qui engendrait « Trouve les cols. », GN07) ; le raster `mnt` ajouté à
`couche_par_valeur` a déplacé le tirage et la fuite a disparu : la liste est de nouveau vide. Au jeu complet, le tirage déplacé par les familles neuves a fait sortir une
tournure de `conversion_coordonnees` (« Convertis le point … en coordonnées UTM », emballée par un
gros projet) : elle devient « Convertis-moi ».

**Familles neuves ou renforcées** (table des familles de `entrainement-du-modele.md`), une par leçon, chacune avec son
test :

| Leçon de la remesure | Famille | Test |
|---|---|---|
| `page_size` perdu à côté de `scale` | `export_pdf_echelle_format` | `an_export_at_a_scale_keeps_the_written_page_and_orientation` |
| refus des fonctions absentes | `refus_fonction_absente` | `what_is_refused_as_absent_is_absent_from_the_registry` (mots-clés de `ABSENT_FUNCTIONS` absents des identifiants du registre) |
| options écrites | `options_ecrites` | `a_written_option_is_in_the_plan_and_an_unwritten_one_is_not` |
| champ de vision cumulé | `champ_de_vision_cumule` (poids 4 → 6, deux à six points, décomptes) | `a_count_of_the_points_seeing_each_place_is_a_cumulative_viewshed_of_two_to_six_points` |
| point Lambert-93 vers `geo.*` et `coord.convert` | `point_lambert_vers_geo` | `a_lambert_point_reaches_a_geo_command_through_a_visible_transform` (toutes familles : aucun point de `geo.*` ou de `coord.convert` hors du WGS84 et de l'UTM) |
| nord écrit avant l'est | `ordre_nord_est` | `north_before_east_is_read_by_its_labels` |

Le recoupement en Lambert-93 vise un vrai point au nord des deux stations, comme `recoupement` :
les stations sont ramenées en latitude et longitude par l'inverse de la projection Lambert-93
(`lambert93_to_lat_lon`, constantes publiées de l'IGN, testée sur l'origine de la projection) ; le
plan, lui, reprojette par `data.transform_point`.

**Liste de la séance.** `FIRST_SESSION_FAMILIES` (`training/src/lib.rs`), recopiée dans la commande de la séance plus bas (le test `the_session_command_of_the_doc_names_the_first_session_families` tient la copie égale) : les six
familles neuves ou renforcées, sans les cinq réparées (le rappel tient le reste). Le test
`the_first_session_families_give_the_whole_focused_set_without_a_bar_sentence` vérifie qu'elle
rend 1 800 exemples à la graine 3, chacune présente, sans aucune phrase de barre.

**Poids.** Familles neuves 4 + 6 + 5 + 4 + 4 et cumulé + 2 ; `gros_projet` 128 → 148 et
`redemande` 58 → 76 pour garder les gros projets vers 25 % et les redemandes au-dessus de 4,5 % ;
`carroyage_utm_projet` 4 → 6, le tirage déplacé laissant moins d'une question pour deux recopies
(`the_default_set_never_reprojects_a_metric_layer_unasked_and_asks_for_a_missing_utm_zone`).

**Jeu graine 1** (8 600 exemples, aucun écarté hors `gros_projet`) :

| | Avant (`0043f36`) | Après |
|---|---|---|
| gros projets | 2 106 (24,5 %) | 2 219 (25,8 %) |
| redemandes | 349 (4,06 %) | 450 (5,23 %) |
| refus | 502 | 518 (un tiers de `refus_fonction_absente` sont des presque refus, des plans) |
| plans Lambert-93 → 4326 puis `geo.distance_azimuth` | 29 | 56 |
| … puis `geo.destination_point` / `geo.bearing_intersection` | 0 / 0 | 19 / 17 |
| … puis `coord.convert` | 33 | 77 |
| plans qui portent `curvature` | 0 | 43 |
| exports qui portent `scale` et un format ou une orientation | 0 | 89 |
| plans `terrain.viewshed_cumulative` | 100 | 147 |

**Recette.** Le script Windows de la recette QGIS, hors dépôt :
`outils-cassini\scripts\recette-5-54.ps1`, à côté du dépôt (`-Models`,
`-Project`, `-Phrases`, `-Out`) ; il pose `CASSINI_CORE` sur le noyau installé
(`%LOCALAPPDATA%\Cassini\bin\cassini.exe`), `CASSINI_MODELS` sur le dossier donné et
`QT_QPA_PLATFORM=windows`, lance `qgis-plugin/tests/probe_recette.py` par le Python de QGIS 3.44.15
depuis `CASSINI-nuit`, et écrit la sortie puis `CODE <code>` dans `-Out`. `RECETTE_PS1` de
`nuit-5-54.sh` le prend par défaut.

**Commande de la séance** (après fusion en avance rapide sur `main`, `REV` le commit du worktree,
propre ; accord du propriétaire, GPU libre) :

```
git -C ".../CASSINI-nuit" checkout -q --detach REV && WT=~/cassini-worktrees/5-54-lot-2 \
  bash ~/cassini-entrainement/nuit-5-54.sh export_pdf_echelle_format,refus_fonction_absente,options_ecrites,champ_de_vision_cumule,point_lambert_vers_geo,ordre_nord_est
```

Écrite, pas lancée : la séance attend la revue et l'accord du propriétaire.

## Séance 2 (5.54, 2026-11-12)

La séance 1 (`ajuste-continu-5-54-1`, depuis B, `FIRST_SESSION_FAMILIES`, rappel 0,4 tiré du début
du jeu graine 1) gagne sur les barres élargies, mais la barre de non-oubli la refuse : `ecart_reel`
39 → 35/40, recoupement 2/3 → 0/3. Les causes relevées :

- **refus devenus réflexes** : un dégradé selon un champ numérique, les modèles d'IA du poste, le
  chemin de moindre coût entre deux points, le décompte par zone avec le nom, « en 5 classes »
  devenaient des refus ;
- **l'« aimant » du champ de vision** : environ 600 exemples de champ de vision contre 8 de ligne de
  vue au jeu de la séance ;
- **`data.transform_point` vers 4326** posé sur des points déjà en WGS84 ou en UTM (recoupement) ;
- **oubli des petites familles** du rappel : le début du jeu graine 1 n'en tient que quelques-unes
  (sur 1 500 : 4 recoupements, 4 reclassements, 13 lignes de vue).

**Familles** (`training/src/families.rs`), chacune avec son test :

| Cause | Changement | Test |
|---|---|---|
| refus réflexes | `refus_fonction_absente` poids 6 → 3, un presque refus sur deux (un sur trois avant) ; quatre voisins neufs : chemin de moindre coût entre deux points écrits (`terrain.least_cost_path`), dégradé dit par d'autres verbes, le nombre de classes seul une fois sur deux (`map.graduated_style` et `class_count`), décompte par zone avec le nom (`analysis.count_points_in_polygon` et `label_field`, inventaire et leurres de `decompte_par_zone`, même élision, `de_plural`), questions sur le poste (`model.list`, `system.about` : verbe, objet et ordre tirés, Cassini nommé, autres tournures que celles de `description`) | `what_is_refused_as_absent_is_absent_from_the_registry` |
| un refus nomme une fonction absente | les refus écrits en clair dans `refus` deviennent des constantes `NO_*` (les deux raisons de suppression d'entités fusionnées en une) ; `KNOWN_REFUSALS` les liste toutes (32), chacune avec ses mots-clés absents des identifiants du registre (`ABSENT_FUNCTIONS`, `OTHER_REFUSALS`) | `every_learned_refusal_is_a_known_constant_and_line_of_sight_wordings_never_a_viewshed` (mots-clés ↔ registre ; jeu graine 1 et jeu ciblé de la séance 2 : toute raison de refus est dans la liste, chacune apprise) |
| aimant du champ de vision | `ligne_de_vue` : « voit-on B depuis A », « B est-il visible de A », « B se voit-il depuis A », hauteur de la cible une fois sur deux (une sur trois), et une fois sur trois l'observateur, la cible ou les deux écrits dans un autre système que le MNT (`foreign_point` : WGS84, autre fuseau UTM, Lambert-93 sur un MNT en UTM), recopiés, le noyau les convertit (11.22) ; `champ_de_vision_cumule` poids 6 → 3 ; `ordre_nord_est` : champ de vision d'un tirage sur trois à un sur six, une ligne de vue entre deux points étiquetés prend le sixième libéré | `a_line_of_sight_takes_two_written_points_and_only_the_written_heights` (chaque cas étranger vu), `north_before_east_is_read_by_its_labels` (les quatre commandes) ; « voit-on le/la/l' », « aperçoit-on », « est-il (elle) visible », « se voit-il (elle) » : jamais un champ de vision ni un refus, et la réciproque, `the_viewshed_families_never_use_a_line_of_sight_wording` |
| `transform_point` sur un point WGS84 ou UTM | `recoupement` : trois tournures neuves (dont « le point visé à l'azimut … »), stations en WGS84 ou en UTM toujours recopiées ; `point_lambert_vers_geo`, branche du recoupement : la seconde station en UTM 31N une fois sur deux, recopiée, seule la station en Lambert-93 transformée (jamais une station en WGS84), et toujours en premier : le recoupement rend son point dans le système de la première station, le WGS84 | `a_bearing_intersection_copies_its_wgs84_or_utm_stations_and_transforms_only_lambert_93` (la première station est la transformée, d'un point en 2154 vers 4326) |
| « en 5 classes » refusé | `options_ecrites` : un dégradé qui n'écrit que le nombre de classes (au moins une option, au lieu de deux) | `a_written_option_is_in_the_plan_and_an_unwritten_one_is_not` (une seule option : le nombre de classes, ni méthode ni dégradé) |

Les poids globaux de `ligne_de_vue` (4) et de `recoupement` (3) ne baissent pas : ils les
retireraient du jeu complet, contre la cause d'oubli. `carroyage_utm_projet` passe de 6 à 9 : le
tirage déplacé laissait 35 questions du fuseau pour 71 recopies (36 pour 76 au poids 8)
(`the_default_set_never_reprojects_a_metric_layer_unasked_and_asks_for_a_missing_utm_zone`). Un
test d'étiquettes acceptait « latitude et longitude », pas « la latitude et la longitude », que le
tirage déplacé fait sortir : il les accepte toutes deux.

**Rappel stratifié** (`stratified_recall`, `training/src/lib.rs`). Le rappel n'est plus le début du
jeu graine 1 : il est fait d'exemples du jeu graine 1 **complet** (`generate(1, 8600)`, ce que
`recouvrement.rs` garde déjà), au moins `RECALL_FLOOR` = 15 de chaque famille (ou tous ceux du jeu
complet, s'il en a moins), le reste au poids réel des familles dans le jeu complet (rejets de
`gros_projet` compris). Le quota de la famille `f`, qui a `n_f` exemples au jeu complet, est
`q_f = min(n_f, max(min(15, n_f), ⌊λ·n_f⌋))`, λ le plus grand tel que Σ q_f ≤ le compte demandé ;
le reliquat se comble par les premiers exemples non pris. Le fichier écrit le plancher d'abord (les
15 premiers de chaque famille, dans l'ordre du jeu complet), puis le surplus : la marge de 60 que
`session_mix` coupe ne mord que le surplus. L'entraînement mélange les exemples, l'ordre est sans
effet sur lui. 15 plutôt que 20 : à 20, les gros projets tombaient vers 5 % du rappel.

```
cargo run -p cassini-training --release -- --format chat --seed 1 --count 1560 --rappel-stratifie 15 --out rappel.jsonl
```

Une autre graine que 1, `--familles`, un `--count` au-delà de 8 600 ou un plancher nul : rien n'est
écrit (code 2) ; un rappel qui reprendrait une phrase de barre non plus (code 3, `barres::copies`).
À côté du rappel, `rappel.jsonl.familles.json` donne la famille de chaque ligne et le plancher de
chaque famille, `min(15, n_f)`. La chaîne (`pipeline.py`) :

- lit `RECALL_FLOOR` et `RECALL_VERSION` dans `training/src/lib.rs` et passe toujours
  `--rappel-stratifie 15` au rappel d'une séance (un seul chemin, pas d'option) ;
- refuse avant le GPU un rappel plus court que 15 × le nombre de familles ;
- après l'écart des exemples trop longs et la coupe de la marge, revérifie que le rappel a son
  compte et que chaque famille garde son plancher (sinon arrêt, la famille nommée) ;
- écrit `rappel_plancher` et `rappel_version` dans le maillon de la lignée, et refuse en reprise une
  séance commencée avec l'ancien rappel (maillon sans `rappel_plancher`) ou une autre version de
  l'algorithme. Le plancher de la part du rappel ne change pas
(au moins 0,4) ; la séance 2 la porte à 0,5 (`--part-rappel 0.5`) : 3 000 exemples, 1 500 de rappel
(1 560 tirés) et 1 500 ciblés, sous `FOCUS_COUNT`.

**Comptes** (jeu graine 1, 8 600 exemples ; rappel de 1 500, avant : début du jeu graine 1 ; après :
stratifié, 1 560 tirés) :

| | Avant (`4fc3fe3`) | Après |
|---|---|---|
| gros projets (famille `gros_projet`) | 2 219 (25,8 %) | 2 124 (24,7 %) |
| exemples de redemande (avec `retry`, gros projets compris) | 450 (5,23 %) | 428 (4,98 %) |
| dont famille `redemande` seule (hors gros projets) | 330 | 337 |
| refus | 518 | 464 |
| exemples de `refus_fonction_absente` | 103 | 56 |
| plans `terrain.line_of_sight` | 105 | 145 |
| plans `terrain.viewshed` | 274 | 206 |
| plans `terrain.viewshed_cumulative` | 147 | 79 |
| plans `geo.bearing_intersection` (dont avec `data.transform_point`) | 65 (17) | 58 (10) |
| dégradés au seul nombre de classes | 5 | 26 |
| rappel : plus petite famille | 4 (`recoupement`, `reclassement_raster`) | 15 (toutes) |
| rappel : `ligne_de_vue`, `recoupement` | 13, 4 | 15, 15 |
| rappel : gros projets, sur les 1 500 entraînés | 407 (27,1 %) | 318 (21,2 %) |

Les deux nombres de redemandes ne comptent pas la même chose : 330 (plan de la séance) est la
famille `redemande` seule ; 450 (lot 2, plus haut) compte tous les exemples qui portent une
redemande, y compris celles qu'un gros projet emballe. Les gros projets baissent un peu (2 219 →
2 124) : le tirage déplacé par les poids neufs fait écarter un peu plus d'exemples emballés (124
contre 116) et en tire moins ; ils restent dans la fourchette de 23 à 27 %.

**Liste de la séance.** `SECOND_SESSION_FAMILIES` (`training/src/lib.rs`) : les six de la séance 1
(la séance repart de B, ses gains se réapprennent), plus `ligne_de_vue` et `recoupement`. Dans la
liste (poids 30), elles pèsent 13 % et 10 %. Le test
`the_second_session_families_give_the_whole_focused_set_without_a_bar_sentence` vérifie qu'elle rend
1 800 exemples à la graine 3, chacune présente, sans aucune phrase de barre ; le test
`the_session_command_of_the_doc_names_the_second_session_families` tient égale la commande
ci-dessous.

**Script de nuit.** `nuit-5-54.sh` (hors dépôt) prend `NOM` (sortie, `ajuste-continu-5-54-1` par
défaut), `MES` (relevés, `5-54-mesures` par défaut) et `PART_RAPPEL` (0,4 par défaut), passé à
`--part-rappel`. L'état s'écrit dans `nuit-<NOM>.etat` (`nuit-5-54.etat` pour la séance 1) : une
séance ne vide jamais l'état d'une autre.

**Commande de la séance** (après fusion en avance rapide sur `main`, sans push, `REV` le commit du
worktree, propre ; GPU libre, `ps` vérifié) :

```
git -C ".../CASSINI-nuit" checkout -q --detach REV && WT=~/cassini-worktrees/5-54-seance-2 \
  NOM=ajuste-continu-5-54-2 MES=~/cassini-entrainement/5-54-2-mesures PART_RAPPEL=0.5 \
  bash ~/cassini-entrainement/nuit-5-54.sh export_pdf_echelle_format,refus_fonction_absente,options_ecrites,champ_de_vision_cumule,point_lambert_vers_geo,ordre_nord_est,ligne_de_vue,recoupement
```

**Installation** : seulement si `nuit-ajuste-continu-5-54-2.etat` (l'état de la séance 2 ; celui de
la séance 1, `nuit-5-54.etat`, reste lisible) dit « VERDICT non-oubli : installable » et que
`[annecy] SCORE` vaut au moins 16/20 ; B reste installé à côté. Le juge est `non_oubli.py`, contre
`reference-non-oubli/`.

Écrite, pas lancée : la séance attend la revue et l'accord du propriétaire.

## Séance 3 (5.54, 2026-11-12)

La séance 2 (`ajuste-continu-5-54-2`, depuis B, `SECOND_SESSION_FAMILIES`, rappel stratifié 0,5)
gagne partout, mais la barre de non-oubli la refuse : `ecart_reel` 39 → 35/40 et `question_reel`
45 → 43/47. Les causes relevées :

- **plans d'urbanisme à 4 étapes rendus en 3**, une étape de trop, un opérateur faux (`<` pour
  `<=`, `=` pour `!=`), un refus au lieu d'une question ;
- **plan au lieu d'une question** quand la valeur demandée manque aux valeurs connues d'un champ, ou
  quand le champ manque ;
- **dilution** : le jeu ciblé de la séance 2 n'avait que 6 plans à 4 étapes sur 1 800 et aucune
  question ; le jeu graine 1, aucune question de valeur absente (aucune famille ne l'apprenait).

La séance 3 repart de B et garde tout l'acquis de la séance 2 (familles, rappel stratifié à 0,5,
refus rééquilibrés).

**Familles** (`training/src/families.rs`), chacune avec son test :

| Cause | Changement | Test |
|---|---|---|
| valeur absente : plan au lieu d'une question | famille neuve `question_valeur_absente` (poids 5) : une couche à champ texte dont toutes les valeurs sont montrées (clé `values`, au plus `MAX_VALUES` = 10), la valeur demandée tirée des valeurs du thème hors des valeurs listées (une listée retirée si toutes le sont ; jamais une valeur dont la forme normalisée contient une valeur listée ou y est contenue) ; trois branches : le filtre seul, la cible filtrée à une distance d'une référence (PDF une fois sur quatre), le zonage « en zone {code} » sans aucune valeur de la catégorie (`in_zone_category` : « zone A » demandée à côté de `AUc` est absente). Deux fois sur trois la question (`missing_value_question` : la couche, le champ, la valeur telle que la demande l'écrit et les valeurs listées, quatre tournures), une fois sur trois la même phrase avec la valeur listée, qui rend le plan. Une question n'est jamais tirée quand une autre couche ou un autre champ du rendu (cible, référence, distraction, champ de nom) porte la valeur, ses formes d'adjectif comprises. Une fois sur six, un contraste : la valeur cherchée dans un champ de nom, montré sans clé `values`, rend le plan avec la valeur écrite (`contains`, `begins_with`), jamais une question | `a_missing_value_asks_with_the_known_values_and_a_listed_one_is_a_plan` (question ⇔ valeur hors des valeurs listées, valeur citée écrite dans la demande et listée nulle part ailleurs, plan ⇔ valeur listée, opérateur du zonage d'après les valeurs montrées, chaque branche vue, champ sans `values` → plan, aucun refus) |
| champ absent dans un plan long | `question_champ_absent` poids 5 → 10 (la question courte d'avant garde la moitié, soit son poids de 5) ; une fois sur quatre, le champ manque à une demande à plusieurs conditions (cible filtrée et distance, ou parcelles constructibles et distance, PDF une fois sur quatre) → question ; une fois sur quatre, la même demande avec le champ présent → le plan (contraste) ; champ absent, aucun autre champ de la couche ne liste la valeur écrite | `a_missing_field_in_a_long_request_asks_and_a_present_one_plans` |
| opérateur faux | `numeric` : les quatre opérateurs à parts égales, deux tirages sur huit chacun (avant : `gt` 3/7, `lt` 2/7, `gte` et `lte` 1/7) ; `filtered_target` : la différence (`ne`) à deux tirages sur huit (un sur sept) | `several_conditions_vary_operators_and_lose_no_step` (les six opérateurs vus ; `gt`, `lt`, `gte`, `lte` chacun entre 20 et 30 % des sélections numériques de `conditions_multiples` ; `ne` au-dessus de 33 % des `eq` et `ne` de `filtered_target`, 25 % avant) |
| étape perdue ou de trop | aucun changement de forme : `conditions_multiples` et `constructible` portent déjà les plans à 3, 4, 5 et 6 étapes ; ils entrent au jeu ciblé | `a_long_plan_has_one_step_per_written_condition_and_no_more` (une sélection par condition d'attribut écrite, comptée par le générateur là où il écrit la tournure (`written_condition`, sans tirage) ; un tampon par distance écrite, le PDF si et seulement si la demande le nomme, chaque étape sert à une suivante, longueurs 2 à 6 vues) |
| question coupée dans un gros projet | `validate` écarte (rejet compté) un exemple dont la question cite un champ à valeurs que l'inventaire montré ne porte plus avec toutes ses valeurs (`Example::listed`, réécrit par `big` avec les identifiants courts) : la vue triée d'un gros projet peut ôter un champ à valeurs que la demande ne nomme pas | `a_missing_value_question_in_a_big_project_keeps_its_field_or_is_rejected` (gardé : le champ montré avec toutes ses valeurs ; le champ ôté : écarté) ; `no_family_produces_rejected_examples` admet ce motif |

Le refus appris reste une constante de `KNOWN_REFUSALS` au jeu ciblé de la séance 3 aussi
(`every_learned_refusal_is_a_known_constant_and_line_of_sight_wordings_never_a_viewshed`).

**Poids.** `question_valeur_absente` 5, `question_champ_absent` 5 → 10 : total 570 → 580, `gros_projet`
(148) et `redemande` (76) inchangés.

**Comptes** (jeu graine 1, 8 600 exemples ; jeu ciblé, graine 3, 1 800 exemples, séance 2 avant,
séance 3 après ; rappel stratifié, 1 560 tirés, compté sur les 1 500 premiers) :

| | Avant (`51370b1`) | Après |
|---|---|---|
| graine 1 : gros projets (famille `gros_projet`) | 2 124 (24,7 %) | 2 064 (24,0 %) |
| graine 1 : exemples de redemande (avec `retry`) | 428 (4,98 %) | 451 (5,24 %) |
| graine 1 : plans à 4 étapes (dont `conditions_multiples`, `constructible`, `gros_projet`) | 244 (77, 71, 41) | 264 (66, 77, 51) |
| graine 1 : plans à 5 étapes | 187 | 185 |
| graine 1 : questions (famille `question_champ_absent`, `question_valeur_absente`) | 887 (91, 0) | 990 (124, 56) |
| graine 1 : refus | 464 | 418 |
| graine 1 : sélections `eq`, `ne`, `gt`, `lt`, `gte`, `lte` | 1 681, 145, 117, 72, 51, 44 | 1 704, 122, 72, 64, 81, 71 |
| jeu ciblé : plans à 4 étapes (toutes familles, PDF compris) | 6 | 231 (12,8 %) |
| jeu ciblé : plans à 5 étapes | 0 | 155 |
| jeu ciblé : questions (de valeur absente, de champ absent) | 0 | 266 (81, 185), 14,8 % |
| jeu ciblé : refus | 104 | 38 |
| rappel : plans à 4 étapes, à 5 étapes | 44, 26 | 38, 28 |
| rappel : `question_champ_absent`, `question_valeur_absente` | 15, — | 26, 15 |
| rappel : `conditions_multiples`, `constructible` | 38, 22 | 33, 22 |
| rappel : plus petite famille | 15 | 15 |

Les écarts admis. Au jeu ciblé, les refus passent de 104 à 38 : les cinq familles neuves de la liste
n'en apprennent pas, et `refus_fonction_absente` y pèse moins (3 sur 71 au lieu de 3 sur 30) ; le
jeu graine 1 et le rappel gardent chaque refus connu (`every_learned_refusal…`). Au rappel, les plans
à 4 étapes passent de 44 à 38 : le rappel suit les poids réels du jeu graine 1, que les familles
neuves diluent, et le jeu ciblé en apporte 231. Au jeu graine 1, `gt` tombe de 117 à 72, au niveau
de `lt`, `gte` et `lte` : c'est voulu (parts égales, l'a priori 3:1 de `gt` sur `lte` étant la
cause), et `ne` (122) reste au niveau d'avant. Les rejets de `gros_projet` passent de 124 à 112.

**Liste de la séance.** `THIRD_SESSION_FAMILIES` (`training/src/lib.rs`) : les huit de la séance 2,
plus `conditions_multiples`, `constructible`, `distance_reference_filtree` (le contraste à trois
étapes, « pas d'étape de trop »), `question_champ_absent` et `question_valeur_absente`. Poids de la
liste : 71, dont 42 % aux huit de la séance 2. Le test
`the_third_session_families_give_the_whole_focused_set_without_a_bar_sentence` vérifie qu'elle
commence par la liste de la séance 2, rend 1 800 exemples à la graine 3, chacune présente, sans
aucune phrase de barre, avec au moins 8 % de plans à 4 étapes et 10 % de questions ; le test
`the_session_command_of_the_doc_names_the_third_session_families` tient égale la commande
ci-dessous.

**Commande de la séance** (après fusion en avance rapide sur `main`, sans push, `REV` le commit du
worktree, propre ; GPU libre, `ps` vérifié) :

```
git -C "/mnt/c/Users/kevin/Downloads/Projet code/CASSINI-nuit" checkout -q --detach REV && WT=~/cassini-worktrees/5-54-seance-3 NOM=ajuste-continu-5-54-3 MES=~/cassini-entrainement/5-54-3-mesures PART_RAPPEL=0.5 setsid nohup bash ~/cassini-entrainement/nuit-5-54.sh export_pdf_echelle_format,refus_fonction_absente,options_ecrites,champ_de_vision_cumule,point_lambert_vers_geo,ordre_nord_est,ligne_de_vue,recoupement,conditions_multiples,constructible,distance_reference_filtree,question_champ_absent,question_valeur_absente
```

**Installation** : seulement si `nuit-ajuste-continu-5-54-3.etat` dit « VERDICT non-oubli :
installable » et que `[annecy] SCORE` vaut au moins 16/20 ; B reste installé à côté. Le juge est
`non_oubli.py`, contre `reference-non-oubli/`.

Écrite, pas lancée : la séance attend la revue et l'accord du propriétaire.

## Formulations de terrain (ticket 5.53, livrable 4, 2026-11-11)

Les familles de géométrie et de terrain n'écrivent plus leurs tournures en phrases entières : chaque
notion est une **liste de synonymes nommée** de `training/src/families.rs` (forme de `TOPO_WORDS` :
la tournure sans le verbe), assemblée avec une liste de verbes. Règle : **une tournure, un
paramètre** — chaque liste est liée à une commande et, pour les nords, à la valeur de `north`.
Quelques tournures d'avant (« Recoupe la visée … avec celle … », « Quel gisement faut-il prendre
… », « Montre la zone vue depuis … ») restent des branches à côté des listes.

- Nords : `TRUE_NORTH_WORDS` et `TRUE_NORTH_HEADINGS` (« l'azimut vrai », « à {az} par rapport au
  nord géographique » → `north` absent, D1), `GRID_NORTH_WORDS` et `GRID_NORTH_HEADINGS` (« le
  gisement », « l'azimut en nord UTM », « par rapport au quadrillage UTM » → `grid`),
  `MAGNETIC_NORTH_WORDS` et `MAGNETIC_NORTH_HEADINGS` (« l'azimut à la boussole », « le cap
  magnétique » → `magnetic`) ; les listes en `_WORDS` servent `geo.distance_azimuth`, celles en
  `_HEADINGS` (l'azimut `{az}` écrit dedans) `geo.destination_point`. Une demande ne parle que
  d'un nord ; « l'azimut » ou « la direction » nus valent le nord vrai.
- Mesures et verbes : `DISTANCE_WORDS` (« à vol d'oiseau », « géodésique », « en ligne droite »),
  `DISTANCE_QUESTIONS` (« combien de kilomètres séparent A de B », « quelle distance sépare A de
  B »), `MEASURE_VERBS`, `DESTINATION_VERBS` (« reporte un point », « projette », « depuis …,
  avance de », « je pars de … et je marche …. Où suis-je »), `INTERSECTION_WORDS`
  (`geo.bearing_intersection`, nord vrai seul : « le recoupement », « l'intersection des relèvements
  pris depuis »).
- Terrain : `SLOPE_WORDS` (pente, inclinaison, déclivité), `ASPECT_WORDS` (« les versants du MNT, à
  l'adret et à l'ubac » compris), `HILLSHADE_WORDS` (estompage, relief ombré, avec leurs verbes),
  `PEAK_WORDS` (points culminants, dominants), `VIEWSHED_WORDS` (bassin visuel),
  `LINE_OF_SIGHT_WORDS` (intervisibilité, vue directe), `CUMULATIVE_VIEWSHED_WORDS`, assemblées par
  `DEM_PRODUCT_VERBS` ou des verbes propres à la famille. Les réglages (unité, hauteurs, rayon,
  soleil, nombre) restent des clauses à part.
- Conversion et PDF complétés : degrés décimaux, coordonnées GPS (WGS84), coordonnées MGRS,
  référence USNG (`convert_words`), « en RGF93 / Lambert-93 » (`TO_LAMBERT`), « quadrillage
  kilométrique UTM », « quadrillage MGRS », « méridiens et parallèles » (grilles du PDF).

**Tournures ambiguës** (`AMBIGUOUS_TERMS`, jamais engendrées, lues mot à mot) : « cap » sans
« magnétique », occurrence par occurrence ; « gisement » avec « Lambert » sous toutes ses formes,
« nord Lambert » (le gisement du noyau est UTM, D2) ; « coordonnées kilométriques » sans système
nommé ; degrés, minutes et secondes (« DMS », « sexagésimal ») ; « relèvement », « recoupement » ou
« recoupe » avec « boussole » (D4) ; « où suis-je » avec une visée, un repère ou un relèvement
(relèvement inverse, D5 ; permis au bout d'un report de point) ; « crêtes », « ligne de crête » et
« points cotés » pour les sommets ; « triangulation ». Les cas laissés au noyau (gisement
Lambert-93, déclinaison en un point, `north` sur l'intersection, relèvement inverse) sont en
`deferred-work`.

Cinq tests les tiennent : `every_wording_of_every_list_is_generated` (chaque tournure tirée au
moins une fois, entière et bornée, dans la branche de sa commande),
`a_wording_is_recognised_only_as_drawn` (le contrôle lui-même),
`a_request_speaks_of_one_north_and_its_plan_carries_it` (un seul nord par demande, son `north` au
plan), `every_ambiguous_term_is_caught_and_its_neighbours_are_not` (chaque entrée de
`AMBIGUOUS_TERMS` épinglée) et
`the_default_set_has_every_wording_list_one_north_per_request_and_no_ambiguous_term` (graines 1 à
5 : aucune tournure ambiguë, aucun mélange de nords ; graine par défaut : chaque liste présente
dans les demandes de sa commande). Poids, graine et `DEFAULT_COUNT` inchangés ; le jeu engendré
change (349 redemandes sur 8 600 à la graine 1, 4,06 %, au bas de la fourchette de 4 à 7 %), et
le modèle ne l'apprend qu'au prochain entraînement.

## Séance continue 5.59 : mesurée, refusée (2026-11-15)

Séance repartie de `ajuste-continu-5-58-1` (le modèle installé) avec les 13 familles de 5.58-1 et
`couche_par_valeur`, rappel à 0,5, 3 000 exemples, graine torch 1 (script `nuit-5-59.sh`, hors
dépôt). Sortie `ajuste-continu-5-59-1`, copiée dans `cassini-modeles`, **non installée**.

**Avant la séance.** Le jeu ciblé à 14 familles reprenait « Trouve les cols. » (GN07) à
l'identique : le pipeline l'a refusé. Le contrôle par famille seule ne le voyait pas, car chaque
retrait d'une famille déplace le tirage. Sur 8 graines à 20 000 exemples, c'était la seule
collision de `couche_par_valeur`. La tête « Trouve » est écartée pour la valeur `Col`, comme
« Sélectionne » l'est pour la phrase de la recette 5.50 (`c4b7266`).

**Mesures (GPU), modèle installé → candidat.**

| | 5-58-1 | 5-59-1 |
|---|---|---|
| plan_reel | 44/48 | 43/48 |
| question_reel | 46/47 | 46/47 |
| ecart_reel | 38/40 | 36/40 (baisse) |
| echelle_utm_reel | 42/44 | 43/44 |
| terrain_reel | 37/44 | 40/44 |
| epic11_reel | 45/49 | 43/49 (baisse) |
| style_reel | 36/42 | 39/42 |
| par_commande_reel | 89/99 | 86/99 (baisse) |
| recette d'Annecy | 18/20 | 17/20 |
| gros projet | 7/7 | 7/7 |
| v3 (20 phrases) | 18/20 | 17/20 |
| v4 (20 phrases neuves) | non mesurée | 17/20 |

Verdict du juge de non-oubli : **refusé** (trois baisses : `ecart_reel`, `epic11_reel`,
`par_commande_reel`). Les barres de recette sont tenues, mais le juge ne tolère pas la baisse.

**Sort de GN07 : raté, inchangé.** « Trouve les cols. » part encore sur le raster `mnt-annecy-5m`
(question « champ de type de relief ») au lieu de `detail_orographique.nature = Col`. GN06
(« terrains de tennis » → « Petit terrain multi-sports ») est un raté nouveau de la v3. Les trois
ratés de la v4 (HN03 « cascades », HN08 « lavoirs », HN10 « gares de téléphérique ») sont des
questions posées sur une phrase claire : la famille `couche_par_valeur` n'a pas réglé le défaut
« valeur rare → question ».

Relevés bruts hors dépôt : `~/cassini-entrainement/5-59-1-mesures/`. Le modèle installé reste
`ajuste-continu-5-58-1`. Piste non vérifiée : montrer autrement les valeurs d'une table qui en
porte beaucoup, plutôt que d'entraîner encore.

## Nuit d'expérience 5.55 : départ de zéro contre séance continue (2026-11-16)

Deux modèles comparés au modèle installé `ajuste-continu-5-58-1`, par le même juge de non-oubli et
les mêmes relevés de référence. Générateur au commit `31d1320`.

- **Bras « base »** : `base-5-55`, entraîné de zéro sur le jeu complet (8 600 exemples, graine
  torch 1), par `training/entrainement/nuit-5-55.sh base`. Copié dans `cassini-modeles`, **non
  installé**.
- **Bras « continu »** : pas refait. La séance 5.59 (`ajuste-continu-5-59-1`) avait mêmes entrées :
  parent `ajuste-continu-5-58-1`, 14 familles, rappel 0,5, 3 000 exemples, graine 1, et un code
  d'entraînement identique (`c4b7266`, rien d'utile à l'entraînement n'a changé depuis). Son
  rejeu (lancé puis arrêté au début) aurait coûté 2 à 3 h de GPU pour le même résultat ; décision
  du propriétaire du 2026-11-16.

**Durées** (`rapport.json`, secondes).

| | base-5-55 | continu (5-59-1) |
|---|---|---|
| exemples | 8 600 | 3 000 |
| entraînement | 8 195 s (2 h 17) | 2 438 s (41 min) |
| chaîne entière (fusion, GGUF, validation) | 9 338 s (2 h 36) | 3 500 s (58 min) |

**Barres, modèle installé → candidat** (GPU).

| | installé 5-58-1 | base-5-55 | continu 5-59-1 |
|---|---|---|---|
| validation (300) | 293 | 289 | 289 |
| plan_reel | 44/48 | 45/48 | 43/48 |
| question_reel | 46/47 | 46/47 | 46/47 |
| ecart_reel | 38/40 | 35/40 (baisse) | 36/40 (baisse) |
| echelle_utm_reel | 42/44 | 40/44 (baisse) | 43/44 |
| terrain_reel | 37/44 | 37/44 | 40/44 |
| epic11_reel | 45/49 | 44/49 | 43/49 (baisse) |
| style_reel | 36/42 | 37/42 | 39/42 |
| par_commande_reel | 89/99 | 80/99 (baisse) | 86/99 (baisse) |
| recette d'Annecy | 18/20 | **20/20** | 17/20 |
| gros projet | 7/7 | 7/7 | 7/7 |
| v4 (20 phrases neuves) | non mesurée | 16/20 | 17/20 |
| **Verdict du juge** | | **refusé** | **refusé** |

**Par commande** (3 phrases chacune ; seules les commandes qui bougent). Total 89 → 80 pour la
base, 89 → 86 pour le continu.

| commande | installé | base | continu |
|---|---|---|---|
| analysis.isochrone | 3 | 2 | 2 |
| analysis.count_points_in_polygon | 3 | 2 | 3 |
| data.convert_raster | 3 | 2 | 2 |
| data.reproject | 2 | 1 | 2 |
| geo.bearing_intersection | 3 | 2 | 3 |
| geo.destination_point | 3 | 2 | 3 |
| layer.remove | 3 | 3 | 2 |
| map.graduated_style | 2 | 3 | 2 |
| model.list | 2 | 2 | 3 |
| raster.reclassify | 2 | 1 | 2 |
| raster.weighted_overlay | 3 | 2 | 3 |
| terrain.aspect | 3 | 2 | 3 |
| terrain.hillshade | 2 | 3 | 2 |
| terrain.line_of_sight | 3 | 2 | 3 |
| terrain.peaks | 3 | 3 | 2 |
| terrain.viewshed_cumulative | 2 | 1 | 2 |

**Lecture.** Aucun des deux n'est installable. Le départ de zéro coûte 3,6 fois plus de temps
d'entraînement et perd davantage sur les commandes rares (9 phrases de moins, contre 3), mais il
est le seul à améliorer la recette d'Annecy (20/20). La séance continue est moins chère et plus
proche de l'installé, sans le dépasser. L'écart de validation (289 contre 293) et le v4 (16 contre
17/20) ne départagent pas. **Décision du propriétaire : à consigner dans le plan.**

Relevés bruts hors dépôt : `~/cassini-entrainement/5-55-mesures/base-5-55/` et `5-59-1-mesures/`.

## Ré-entraînement de 10.17 (ticket 17, 2026-11-21)

**État : préparé, non lancé.** Cette section est écrite avant la nuit ; les lignes « Résultat » sont à remplir par le propriétaire après la séance. Rien n'est installé ni poussé par l'assistant.

**Familles ajoutées** (`training/src/families.rs`, poids 4 chacune, une famille par commande retenue par le diagnostic de `docs/couverture-phrases-reelles.md`) :

| famille | commande | ce qu'elle enseigne |
|---|---|---|
| `longueurs_par_zone` | `analysis.sum_line_lengths` | la couche de polygones (communes ou quartiers) puis la couche de lignes (routes, rivières, pistes, lignes électriques, canalisations) ; `unit` posé seulement quand la phrase dit « kilomètres » ou « en mètres » ; `label_field` recopié de l'inventaire trois fois sur quatre |
| `fusion_par_champ` | `analysis.dissolve` | un champ texte de la couche (deux une fois sur quatre), recopié de l'inventaire, jamais deviné |

Les huit autres commandes de l'epic 10 sans famille (`analysis.area`, `difference`, `join_table`, `statistics_by_category`, `geocode.ban`, `layout.export_atlas`, `network.prepare`, `network.shortest_path`) n'en reçoivent pas : aucune ne pèse sur les 31 phrases réelles nécessaires (décision 4 du ticket). Leurs phrases de `par_commande` restent à passer contre le modèle neuf.

**Ordre à respecter.** (1) 10.33 est construit et commité avant la nuit, sinon le modèle est ré-entraîné sur un catalogue qui bouge. (2) Le commit des familles est le même dans le worktree entraîné et dans `CASSINI-nuit` (les gardes de `nuit-5-55.sh` l'exigent), arbres propres, GPU libre.

**Gardes avant la nuit** (sans GPU, dans le dépôt) :

```powershell
cargo test -p cassini-training                       # familles, garde anti-fuite (recouvrement.rs), barres
cargo fmt --all -- --check
cargo clippy -p cassini-training --all-targets -- -D warnings
```

**Commande de la nuit** (WSL, reprise du bras continu de `nuit-5-55.sh` : départ du modèle installé (dossier `continu-5-61b`), 3 000 exemples dont la moitié de rappel, graine torch 1, générateur à `--seed 1`, juge de non-oubli `non_oubli.py` contre `reference-non-oubli-5-58-1`) :

```bash
cd ~/cassini-worktrees/5-55        # le worktree au commit des familles
PARENT=~/cassini-entrainement/continu-5-61b \
NOM_CONTINU=continu-17-1 \
bash training/entrainement/nuit-5-55.sh continu longueurs_par_zone,fusion_par_champ
```

Le parent doit contenir `rapport.json` et `travail/adaptateur-hf/adapter_model.safetensors`. Si le dossier du modèle installé porte un autre nom, le donner à `PARENT`. Durée attendue : environ une heure (52 min pour `continu-5-61b`). Le script copie le modèle dans `cassini-modeles/continu-17-1` **sans l'installer**, puis passe `plan_reel`, `question_reel`, `ecart_reel`, `echelle_utm_reel`, `terrain_reel`, `epic11_reel`, `style_reel`, `par_commande_reel`, les recettes d'Annecy, du gros projet et v4, et le juge. L'état est dans `~/cassini-entrainement/nuit-continu-17-1.etat`.

À passer en plus, à la main, contre `continu-17-1` (jamais mesurées contre un vrai modèle) : les phrases NEA1 à NEA3, CHE1 à CHE3, PRE1 à PRE3 et ATL1 à ATL3 de `ai/tests/par_commande/phrases.json` (essai `par_commande_reel`, inclus dans la liste ci-dessus).

**Résultat de non-oubli.** *À remplir par le propriétaire* : verdict du juge, `plan_reel` n/48 (barre 44/48), `question_reel`, `terrain_reel`, `par_commande_reel`, Annecy, gros projet, v4, durée d'entraînement, et la décision d'installer ou non. Si le juge refuse, la séance est consignée ici comme celles de 5.61, le modèle installé reste en place.


## Deux familles après l'essai réel `echelle_utm_reel` (10.17, suite)

**État : générateur modifié, ré-entraînement from scratch non lancé.** Aucun résultat mesuré : les deux familles n'ont pas encore été apprises par un modèle. Elles répondent à deux phrases perdues par `base-17-1` à l'essai `echelle_utm_reel` (`ai/tests/echelle_utm_reel/phrases.json`).

| famille (poids 4) | commande | ce qu'elle enseigne |
|---|---|---|
| `plus_court_chemin` | `network.shortest_path` | un seul appel sur la couche de routes de l'inventaire, `mode` fermé (`walk` pour « à pied », « en marchant », « à la marche » ; `car` pour « en voiture », « en auto », « en véhicule », « par la route »), `start` et `end` avec leur code EPSG (UTM 31N ou 32N, Lambert-93, WGS84). Jamais `geo.distance_azimuth` ni `terrain.least_cost_path` : la phrase nomme un réseau, pas un relief. Corrige EU34, où le modèle composait ces deux commandes faute d'exemple. |
| `export_pdf_titre_thematique` | `layout.export_pdf` | un titre qui nomme une couche ou un thème (« Réseau routier communal », « Zones inondables »...) est un `title`, pas un choix de couches ; `scale` posé seulement quand la phrase écrit une échelle. Corrige EU13, refusé à tort par fuite de `NO_LAYER_CHOICE`, qui reste intacte pour « une carte qui ne montre que les gares et les routes ». |

Garde-fous : aucun titre ne vaut « Réseau routier » seul (titre de EU13), aucune tournure ne reprend « par les routes » d'EU34 ; `training/tests/recouvrement.rs` reste vert. La barre de gros projets du rappel stratifié passe de 17 à 15 % (227 sur 1 500 avec ces deux planchers de 15), comme à chaque famille ajoutée depuis 5.58.

Pour les inclure dans une séance continue : `bash training/entrainement/nuit-5-55.sh continu plus_court_chemin,export_pdf_titre_thematique` ; pour un ré-entraînement complet, elles font partie du jeu par défaut. Les décisions de ré-entraînement et les mesures restent au propriétaire.

### Sept commandes sans famille (2026-11-22, essai réel de `base-22-1`)

**Cause.** Un essai réel de `base-22-1` a montré que sept commandes du registre n'avaient aucune famille d'entraînement : le modèle n'en avait jamais vu un seul exemple, donc il ne savait pas les écrire. Ce sont `analysis.area`, `analysis.statistics_by_category`, `geocode.ban`, `layout.export_atlas`, `network.prepare`, `analysis.difference` et `analysis.join_table`. Sept familles étroites les couvrent maintenant : `surface_des_entites`, `statistiques_par_categorie`, `geocodage_ban`, `atlas_pdf`, `preparation_reseau`, `difference_de_couches` et `jointure_de_tableau` (poids 3 ou 4, de 5 à 7 tournures chacune, couches et champs toujours recopiés de l'inventaire). Pour la jointure, l'inventaire montre maintenant un tableau CSV sans géométrie, comme le noyau le rend.

**Pour que ça ne se reproduise pas.** Le test `training/tests/couverture.rs` lit la liste des commandes dans le registre lui-même, tire des exemples de chaque famille, et échoue en nommant toute commande qu'aucune famille ne produit. Seules en sont dispensées les commandes dictées par le noyau (elles ne sont jamais offertes au modèle) et les commandes de test. Avant les sept familles, le test échouait en nommant exactement ces sept commandes. Toute commande ajoutée au registre devra désormais venir avec sa famille.

**Réglages.** Le poids de `gros_projet` passe de 152 à 172, pour garder environ un quart de gros projets dans le jeu complet. La barre de gros projets du rappel stratifié passe de 15 à 10 % (152 sur 1 500, contre 227 avant : sept planchers de 15 de plus).

**État : le ré-entraînement n'a pas encore été relancé.** Les sept familles n'ont pas été apprises par un modèle ; aucun résultat n'est mesuré. La décision de relancer reste au propriétaire.


## Résultat de non-oubli de 10.17 : `base-17-1` (2026-11-21)

Le parent `continu-5-61b` a trois maillons : la chaîne a refusé le bras `continu` (« recalage »). La nuit a donc été un entraînement de zéro (`base`, jeu complet de 8 600 exemples, graine 1, 537 pas, 2 h 27). Validation : 284/300 (94,7 %). Juge `non_oubli.py` contre `reference-non-oubli-5-58-1` : **refusé**, pour une seule raison, `echelle_utm_reel` en baisse (42/44 à 37/44, seuil 33 tenu). Tout le reste tient ou progresse (`plan_reel` 44/48, recette Annecy 19/20, `terrain_reel` 40/44, `epic11_reel` 46/49). Le modèle n'est pas installé ; c'est au propriétaire de décider.

Deux incidents de chaîne, à corriger durablement : la construction de `llama-server` échoue sur l'interface web préconstruite (il faut `-DLLAMA_USE_PREBUILT_UI=OFF`), et la détection de l'architecture CUDA exige `LD_LIBRARY_PATH=/usr/lib/wsl/lib` sous WSL.

# Extension Cassini pour QGIS (traceur)

Licence GPL, comme QGIS. L'extension ne contient aucun binaire : le noyau
`cassini` s'installe à part, avec le paquet Cassini. Rien n'est téléchargé.

## Installation manuelle depuis le dépôt

1. Dans QGIS (3.44 ou plus), ouvrez *Extensions > Installer/Gérer* puis repérez le
   dossier des extensions : *Préférences > Profils utilisateur > Ouvrir le dossier
   du profil actif*, sous-dossier `python/plugins`.
2. Copiez (ou liez) le dossier `qgis-plugin/cassini_qgis` dans ce dossier.
3. Redémarrez QGIS, puis activez *Cassini* dans *Extensions > Installer/Gérer*.
4. Ouvrez ou enregistrez un projet : le panneau Cassini affiche la version du
   noyau et celle du protocole.

## Où l'extension cherche le noyau (dans cet ordre)

1. le réglage QGIS `cassini/core_path` (rempli par le bouton « Choisir le noyau »
   du panneau) ;
2. la variable d'environnement `CASSINI_CORE` ;
3. l'emplacement d'installation : `%LOCALAPPDATA%\Cassini\bin\cassini.exe`
   (Windows) ou `~/.local/share/cassini/bin/cassini` (Linux) ;
4. le `PATH`.

## Tests

Sans QGIS : `python -I -m unittest discover -s qgis-plugin/tests`.

Sonde d'annulation sous le vrai QGIS (jeu hors dépôt `../donnees-test-cassini/`) :
`python-qgis-ltr.bat qgis-plugin/tests/probe_cancel.py` -> `RÉSULTAT : OK`.

Sonde de la chaîne fixe d'une ligne de la table fermée [AD-24] sous le vrai QGIS (aucune donnée :
des points synthétiques écrits en GeoJSON dans un dossier temporaire) :
`python-qgis-ltr.bat qgis-plugin/tests/probe_chain.py` -> `RÉSULTAT : OK`, **à lancer sur la série 3
(LTR 3.44) et sur la série 4 si elle est installée** (la CI n'a pas QGIS : ses tests de chaîne sont à
fond double). Elle joue une ligne à deux étapes (tampon fusionné puis enveloppe convexe : un seul
fichier de sortie, la première étape reste un temporaire de QGIS), la ligne `analysis.buffer` avec
`work_epsg` (reprojection puis tampon) et une annulation en cours de chaîne (`qgis.cancelled`, aucun
fichier). Une ligne de la table est une chaîne fixe d'étapes avec sa `chain_version` ; `validate_table`
(lancée par `check_extension.py`) refuse la liste noire du réseau, et l'annulabilité déduite de la
chaîne est écrite dans `tests/table_annulable.json`, que `core/tests/catalogue.rs` confronte au registre.

Sonde du `fid` répété entre deux étapes (bogue 21) sous le vrai QGIS (aucune donnée : lignes et zones
synthétiques écrites en GeoPackage dans un dossier temporaire) :
`python-qgis-ltr.bat qgis-plugin/tests/probe_repeated_fid.py` -> `RÉSULTAT : OK`. `network.prepare` sur un
GeoPackage (en Lambert-93, puis en WGS84 avec retour au système de la couche) écrit sa sortie alors que la
découpe recopie le `fid` sur chaque tronçon, et un `fid` aux valeurs uniques (`analysis.buffer`) reste en
place. Deux `analysis.intersect` sur GeoPackage y servent de contrôle de non-régression : chaîne d'une seule
étape, que la correction ne touche pas. Avec `--sans-correction`, la sonde montre l'échec d'avant
(« UNIQUE constraint failed », `analysis.failed`).

Sonde de bout en bout sous le vrai QGIS et le vrai binaire (fixture synthétique
`fixtures/points-2154.csv` et `fixtures/reseau-grille-2154.geojson`, aucune donnée hors dépôt) : `cargo build --release` puis
`python-qgis-ltr.bat qgis-plugin/tests/probe_end_to_end.py` -> `RÉSULTAT : OK`. Elle
enchaîne `layer.add` (points et réseau), `analysis.buffer`, `analysis.select_by_attribute`,
`analysis.intersect`, `analysis.isochrone` (à pied, puis en voiture) et `layout.export_pdf`, ferme et rouvre le projet,
puis `replay()` demande au noyau `journal.replay` : toutes les étapes sont refaites,
et les sorties des analyses vont sous `replay/`. Le journal garde le même nombre
d'étapes après le rejeu. Le démarrage n'y ajoute rien : l'extension lit les versions
du noyau dans la réponse de `session.hello`. Le CSV et le réseau d'origine sont
inchangés (empreinte). Enfin, un résultat du journal est altéré et le rejeu s'arrête
en nommant l'étape. Il n'y a pas de
bouton de rejeu dans le panneau : il viendra avec l'agent (epic 5).

Sonde des sorties raster du noyau [tickets 4.3, 4.9] sous le vrai QGIS et le vrai binaire (copie
de `fixtures/mnt-plan-incline-2154.tif`, aucune donnée hors dépôt) : `cargo build --release` puis
`python-qgis-ltr.bat qgis-plugin/tests/probe_raster_output.py` -> `RÉSULTAT : OK`. Elle lance
`cassini run terrain.slope` dans un projet temporaire, ouvre la pente par le geste
`layer.open_raster` (une couche raster valide `1-terrain.slope`, une couche neuve à chaque ordre ;
un GeoTIFF corrompu est une erreur nommée, sans chemin, et n'ajoute rien), puis vérifie que
l'inventaire donne au MNT son chemin relatif au projet (`dem/plan-incline-2154.tif`). Le panneau
n'ouvre plus de raster de lui-même : après une commande du noyau qui rend un GeoTIFF
(`terrain.slope`), lancée à la main, dans un plan ou par une IA externe, **le noyau dicte**
`layer.open_raster` et la journalise (ticket 4.9) ; un fichier absent ou illisible est l'erreur de
l'appel, montrée au panneau.

Sonde des sorties vecteur du noyau [AD-30, ticket 11.8] sous le vrai QGIS (copie de
`fixtures/points-2154.geojson`, aucune donnée hors dépôt) : `python-qgis-ltr.bat
qgis-plugin/tests/probe_vector_output.py` -> `RÉSULTAT : OK`. Le geste `layer.open_vector` y
ouvre le GeoJSON écrit par l'écrivain du noyau : une couche valide en `EPSG:2154`, ses 3 points
et les champs `rank`, `elevation`, `prominence` ; un fichier corrompu ou sans système reconnu
est l'erreur `layer.invalid_source`, sans chemin, et n'ajoute rien. Comme pour un raster, le
noyau dicte ce geste après toute commande du noyau qui écrit un GeoJSON.

Sonde de `data.reproject` [epic 10, entrée 7] sous le vrai QGIS et le vrai binaire (couche
synthétique de trois points en EPSG:4326 écrite par la sonde, aucune donnée hors dépôt) :
`cargo build` puis `python-qgis-ltr.bat qgis-plugin/tests/probe_reproject.py` -> `RÉSULTAT : OK`
(`CASSINI_CORE` désigne le binaire s'il n'est pas sous `target/`). Le geste
(`native:reprojectlayer`, une ligne de la table `ALGORITHMS`) ajoute une couche en EPSG:2154 aux
mêmes entités, le point (3 ; 46,5) à moins de 1 cm de l'origine du Lambert-93 ; un code inconnu
de QGIS est `data.unknown_crs`, qui nomme le code, sans rien lancer ni écrire. Par le noyau,
`layer.add` puis `data.reproject`, projet fermé et rouvert : le rejeu rend `identical: true`.
Le fichier d'origine est inchangé (empreinte).

Sonde de `data.convert` [epic 10, entrée 9] sous QGIS 3.44 et le noyau installé, jouée le
2026-11-09 sur une copie du projet de test d'Annecy (hors dépôt, archivée avec son script à
côté du jeu de données) : les gares (CSV en EPSG:4326, 39 entités, noms accentués) converties
en GeoPackage, en Shapefile puis en GeoJSON, `RÉSULTAT : OK` ; chaque fichier est relu par le
pilote de son format, et le Shapefile, écrit en UTF-8 (`.cpg`), garde les accents. Le geste (`native:extractbyexpression` sur `TRUE`, une ligne
de la table `ALGORITHMS`) écrit exactement le fichier du noyau (`1-data.convert.gpkg`,
`2-data.convert.shp` et ses `.shx`, `.dbf`, `.prj`, `.cpg`) sans l'ajouter au projet ; chaque
fichier se rouvre à part avec 39 entités ; `xlsx` est refusé par le noyau
(`registry.invalid_params`), une couche absente est `layer.not_found` ; le rejeu rend
`identical: true` et le CSV d'origine est inchangé (empreinte). `native:savefeatures` n'est pas
employé : sous QGIS 3.44, il tire le pilote de tout ce qui suit le premier point du nom
(`convert.gpkg`) et échoue sur les noms que dicte le noyau.

Garde statique (imports réseau et PyQt directs interdits, taille, versions de
`metadata.txt`) : `python -I qgis-plugin/tests/check_extension.py`.

Recette manuelle du panneau [9.4] (dans QGIS, avec un noyau installé) :

1. Ouvrez un projet : le logo et la saisie grisée sont visibles ; « Démarrage du
   noyau… » puis le bandeau disparaît et la saisie devient active [ticket 6].
2. Dépliez « Mode expert », choisissez `system.about`, cliquez sur Lancer : le
   résultat dit que le noyau répond, le journal porte une ligne « Terminée ».
3. L'arrêt d'une commande n'est pas testable à la main : le binaire réel ne
   contient que `system.about`, les commandes `test.*` n'existant qu'aux tests
   Rust. `request.cancel`, la survie du noyau et le retour de Lancer sont
   couverts par `qgis-plugin/tests/test_tracer.py`.
4. Réglages (engrenage) : basculez FR / EN, les textes changent aussitôt.
5. Sans noyau installé : le bandeau propose « Choisir le noyau ».
6. Ouvrez le même projet dans une seconde fenêtre QGIS. La réponse de
   `session.hello` dit que la session est en lecture seule (`read_only`). Le
   noyau de la seconde fenêtre reste lancé ; son panneau affiche le bandeau « Ce
   projet est ouvert dans une autre fenêtre QGIS. Ici, vous pouvez seulement
   rejouer. », grise saisie, Envoyer, Lancer, modèle et IA externe avec leur
   raison, et ne laisse que « Rejouer le journal » (AD-11). Si `session.hello` rend
   `journal_chain` à l'état `broken` (une ligne du journal modifiée, retirée ou insérée à la main
   depuis son écriture), le panneau l'écrit en clair avec le numéro de la ligne ; il ne bloque rien
   et ne dit rien d'un journal intact ou d'avant le chaînage (en lecture seule, l'avis s'ajoute au
   bandeau). La chaîne garde l'intégrité, pas l'auteur : la dernière ligne modifiée, des lignes
   retirées en fin de journal, ou `prev` et `chain` retirés de toutes les lignes ne se voient pas.
   Fermez la première
   fenêtre, puis « Relancer » dans le bandeau : la session reprend l'écriture.

Recette manuelle de `layer.add` [9.5] (dans QGIS, avec un noyau qui annonce la
commande) :

1. Enregistrez un projet à côté de trois fichiers : un `.gpkg`, un `.shp` et un
   `.geojson` (le jeu `fixtures/parcelles-test.geojson` convient).
2. Panneau, mode expert, commande `layer.add`, champ `path` : le chemin du fichier,
   relatif au projet. Lancez : la couche apparaît dans le projet et le résultat
   donne son SCR et si QGIS la reprojette. Répétez pour chaque format.
3. Le fichier reste intact (taille et date inchangées). Un `.txt` donne
   `layer.unsupported_format`, un fichier abîmé `layer.invalid_source`.
4. Un Shapefile sans `.prj` donne `layer.unknown_crs` : relancez avec le champ `crs`
   (ex. `EPSG:2154`). Le SCR est donné à la couche en mémoire, le fichier reste
   intact. Un `crs` qui contredit celui du fichier donne `layer.crs_conflict`.
5. Une couche de polygones (bogue 3 du backlog) se pose juste au-dessus de la première
   couche cochée qui n'est ni de points, ni de lignes, ni un tableau sans géométrie (un
   raster, une autre surface, un maillage…), dans son groupe, et non en tête ; une surface
   déjà posée au-dessus de points ou de lignes est passée (bogue 7). Sans style propre au
   fichier, son remplissage est transparent (même teinte à 25 %) avec un contour opaque, et
   la carte se voit au travers. La même règle range une sortie de polygones d'une analyse et
   un GeoJSON écrit par le noyau (`layer.open_vector`). Sondes automatiques :
   `python-qgis-ltr.bat qgis-plugin/tests/probe_layer_add_surface.py`, et le contrôle
   « bogue 7 » de `probe_pdf_charge.py`.
6. Un GeoTIFF ouvert (`raster`, bogue 23) ne se pose plus en tête, où il cacherait les
   vecteurs : il va juste au-dessus du premier raster coché posé sous les vecteurs, dans son
   groupe, ou en bas s'il n'y en a pas ; son rendu n'est pas changé. À l'export PDF, une sortie de
   polygones de Cassini encore au symbole plein et posée au-dessus de points ou de lignes
   (projet d'avant les bogues 3 et 7) est dessinée, sur la page seule, éclaircie et sous ces
   couches, mais jamais sous une surface (polygone, raster) qui la cacherait ; le projet n'est pas touché, et une couche de
   l'utilisateur, une sortie déjà éclaircie ou stylée, ou le résultat mis en évidence d'un
   plan restent tels quels. Sonde : le contrôle « bogue 23 » de `probe_pdf_charge.py`.

Recette manuelle du CSV et du GeoParquet [9.6] (jeu `../donnees-test-cassini/`) :

1. `gares-2154.csv` avec `crs` = `EPSG:2154` : 8 points apparaissent (colonnes `X`,
   `Y` par défaut). Sans `crs` : `layer.unknown_crs`, rien n'est ajouté.
2. `villes.csv` avec `crs` = `EPSG:4326` ; pour d'autres noms de colonnes, remplissez
   `x_field` et `y_field`.
3. `villes.parquet` : la couche apparaît avec son SCR. Si le pilote Parquet manque
   dans votre QGIS, `layer.invalid_source`.
4. Les fichiers restent intacts (taille et date inchangées).

Recette manuelle de `layer.add` avec `raster` [10.20] (`fixtures/mnt-colline-2154.tif`) :

1. Mode expert, `layer.add`, champ `raster` (bouton de choix de fichier) : le MNT
   s'ouvre comme couche raster ; le résultat donne `kind` = `raster` et son SCR. `path`,
   `table` et `raster` sont exclusifs (`layer.one_input`) ; `x_field` et `y_field` sont
   refusés avec `raster` ; un `.asc` donne `layer.unsupported_format`.
2. `project.inventory` montre la couche avec `kind` = `raster`, son SCR, `width` et
   `height` en pixels.
3. Un GeoTIFF sans système demande `crs` (`layer.unknown_crs` sinon) ; le fichier reste
   intact, aucun `.aux.xml` n'apparaît à côté.
4. Sonde automatique : `python-qgis-ltr.bat qgis-plugin/tests/probe_layer_add_raster.py`.

Recette manuelle de `project.inventory` et `layer.describe` (jeu
`../donnees-test-cassini/`, noyau qui annonce les commandes) :

1. Projet de test à deux couches, enregistré : mode expert, `project.inventory`
   (aucun paramètre). Le résultat liste les couches dans l'ordre de la légende (haut
   en bas), le SCR du projet et l'étendue d'ensemble ; chaque source est un nom de
   fichier, sans dossier.
2. Projet vide : `layers` est vide et `extent` est `null`, sans erreur.
3. `layer.describe` avec le `layer_id` d'une couche (celui de `project.inventory` ou
   de `layer.add`) : champs et types, étendue, SCR, nombre d'objets et géométrie,
   cohérents avec la table d'attributs. Un id inconnu donne `layer.not_found`, une
   couche raster `layer.not_vector`.
4. Aucune couche ni aucun fichier n'est modifié. Portabilité : copiez le projet avec
   son dossier `<projet>.cassini/` ailleurs ; le journal s'y rejoue à l'identique
   (couvert par `cargo test`, test du journal).

Recette manuelle de `analysis.join_table` [ticket 23] (un CSV sans géométrie, par exemple un
tableau de prix par code INSEE, et une couche de communes ou de parcelles) :

1. `layer.add` avec le champ `table` (sélecteur de fichier ; `path` reste vide, `crs` n'a pas
   de sens) : une couche sans géométrie apparaît, tous ses champs en texte (le code `01001`
   garde son zéro). Donner `path` et `table` ensemble, ou aucun, donne `layer.one_input`.
2. `analysis.join_table` : `layer_id` et `table_layer_id` sont deux listes de couches, `field`
   et `table_field` les champs communs, chacun dans la liste de sa couche. Une couche nouvelle
   porte les colonnes du tableau (un nom déjà pris devient `nom_2`, la clé est recopiée en
   `code_2`) ; `feature_count` est celui de la couche d'origine, `unmatched_count` compte ses
   entités sans ligne dans le tableau, gardées avec des colonnes vides.
3. Une clé en double dans le tableau : la première ligne est retenue. Un champ inconnu donne
   `analysis.unknown_field` ; la même couche des deux côtés, `registry.invalid_params` (refus du noyau, avant tout geste).
4. Sonde sous QGIS 3.44 : `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat" qgis-plugin/tests/probe_join_table.py`
   doit finir par `VERDICT : OK`.

Recette manuelle de `raster.zonal_statistics` [ticket 12] (un MNT GeoTIFF et une couche de communes) :

1. `raster.zonal_statistics` : `raster` est un sélecteur de fichier GeoTIFF (ou `step:k` dans un plan, après
   `terrain.slope` par exemple), `layer_id` une liste de couches de polygones, `label_field` une liste de
   champs, `unit` facultative. Une couche nouvelle porte les champs `_mean`, `_min`, `_max` ; le résumé
   donne une ligne par polygone (100 au plus, `truncated`), chaque valeur avec son unité (`m` par défaut).
2. Un polygone hors du raster est une ligne sans valeur. Un système différent de celui du raster n'est pas
   refusé : QGIS reprojette les polygones (résultat exact, constaté par la sonde). Le raster d'origine reste
   intact et aucun `.aux.xml` n'apparaît à côté (`GDAL_PAM_ENABLED=NO` le temps du geste).
3. Une couche de points : `analysis.bad_params` ; un raster absent : `layer.not_found` ; un fichier qui n'est
   pas un GeoTIFF : `layer.invalid_source` ; un raster à plusieurs bandes ou sans système : `analysis.bad_params`.
4. Sonde sous QGIS 3.44 : `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat" qgis-plugin/tests/probe_zonal_statistics.py`
   doit finir par `VERDICT : OK`.

Recette manuelle de `raster.contour` [ticket 26] (un MNT GeoTIFF d'une bande, avec système) :

1. `raster.contour` : `raster` est un sélecteur de fichier GeoTIFF (jamais `step:k` : le noyau refuse un
   raster chaîné, dont les valeurs ne sont pas des altitudes en mètres), `interval` une distance en m ou km.
   Une couche de lignes nouvelle, champ `elevation`, est ajoutée au projet (`gdal:contour`) ; l'équidistance
   est verticale, donc un MNT en degrés convient si ses altitudes sont en mètres.
2. Le raster d'origine reste intact et aucun `.aux.xml` n'apparaît à côté (`GDAL_PAM_ENABLED=NO`, réglage de
   la configuration et de l'environnement, car `gdal:contour` lance un programme GDAL à part).
3. Un raster absent : `layer.not_found` ; un fichier qui n'est pas un GeoTIFF : `layer.invalid_source` ; un
   raster à plusieurs bandes ou sans système : `analysis.bad_params`. Un QGIS sans `gdal:contour` n'annonce
   pas la commande.
4. Sonde sous QGIS 3.44 : `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat" qgis-plugin/tests/probe_contour.py`
   doit finir par `VERDICT : OK`.

Recette manuelle de `raster.polygonize` [ticket 37] (un GeoTIFF de classes, par exemple un raster reclassé, avec système) :

1. `raster.polygonize` : `raster` est un sélecteur de fichier GeoTIFF (ou `step:k`, un raster reclassé est le cas
   d'usage), `band` une bande facultative (entier à partir de 1, la première par défaut). Une couche de polygones
   nouvelle, un par zone de cellules contiguës de même valeur (quatre voisins, pas de diagonale), champ `value`,
   est ajoutée au projet (`gdal:polygonize`).
2. Le raster d'origine reste intact et aucun `.aux.xml` n'apparaît à côté.
3. Une bande absente du raster (4 sur 3 bandes) : `analysis.bad_params`, avant tout lancement ; un raster absent :
   `layer.not_found` ; pas un GeoTIFF : `layer.invalid_source` ; sans système : `analysis.bad_params`. Un QGIS sans
   `gdal:polygonize` n'annonce pas la commande.
4. Sonde sous QGIS 3.44 : `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat" qgis-plugin/tests/probe_polygonize.py`
   doit finir par `VERDICT : OK`.

Recette manuelle de `raster.align` [ticket 38] (deux GeoTIFF d'une bande avec système, de grilles différentes) :

1. `raster.align` : `raster` et `reference` sont des sélecteurs de fichier GeoTIFF (ou `step:k`), `resampling`
   une liste fermée (`nearest` par défaut, `bilinear`). Un GeoTIFF nouveau est écrit, qui a le système, la
   taille de cellule, l'origine et les dimensions de la référence, et il est ajouté au projet
   (`native:alignsingleraster`, avec l'emprise de la référence).
2. Les deux rasters d'origine restent intacts et aucun `.aux.xml` n'apparaît à côté.
3. Limite constatée par la sonde : si la source ne couvre pas toute la référence, la sortie est rognée à
   l'emprise commune (19 colonnes au lieu de 20 pour 5,5 m manquants) ; sans aucun recouvrement :
   `analysis.failed`, aucun fichier.
4. Un raster ou une référence absent : `layer.not_found` ; pas un GeoTIFF : `layer.invalid_source` ; sans
   système ou à plusieurs bandes : `analysis.bad_params`, avant tout lancement. Un QGIS sans
   `native:alignsingleraster` n'annonce pas la commande.
5. Sonde sous QGIS 3.44 : `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat" qgis-plugin/tests/probe_align.py`
   doit finir par `VERDICT : OK` (la phase 2 cherche le noyau dans `CASSINI_CORE`).

Recette manuelle de `analysis.dissolve` [ticket 24] (une couche de parcelles ou de zones) :

1. `analysis.dissolve` : `layer_id` est une liste de couches, `fields` une liste à cases à cocher des
   champs de cette couche (de un à quatre ; rien à saisir à la main). Une couche nouvelle a une entité par
   combinaison de valeurs ; sa surface est la somme de celles du groupe. Toute géométrie est acceptée.
2. Les entités dont le champ est nul forment un groupe à part ; des morceaux disjoints d'un même
   groupe donnent une seule entité multipartie ; les autres champs ne sont pas agrégés (valeur de
   la première entité du groupe).
3. Un champ inconnu donne `analysis.unknown_field` (avant tout lancement, aucun fichier écrit) ; une
   liste vide, de plus de quatre noms, avec un nom vide ou en double : `registry.invalid_params`.
4. Sonde sous QGIS 3.44 : `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat" qgis-plugin/tests/probe_dissolve.py`
   doit finir par `VERDICT : OK`.

Recette manuelle de `analysis.buffer` [ticket 8] (jeu `../donnees-test-cassini/`) :

1. Ouvrez `gares-2154.csv` avec `layer.add` (`crs` = `EPSG:2154`), puis choisissez
   `analysis.buffer` : la couche se choisit dans la liste, aucun champ `out` n'apparaît.
2. `distance` = `{"value": 500, "unit": "m"}` : une couche de 8 entités apparaît autour
   des gares ; le fichier `.gpkg` est dans `<projet>.cassini/`. `{"value": 0.5, "unit":
   "km"}` donne le même résultat ; `dissolve` à vrai donne 1 entité.
3. Une couche en EPSG:4326 donne `analysis.crs_not_metric` (reprojetez-la d'abord) ; un
   raster donne `layer.not_vector`.
4. Lancez puis arrêtez : `qgis.cancelled`, aucun fichier ne reste dans `<projet>.cassini/`.

Recette manuelle de `analysis.intersect` et `analysis.select_by_attribute` [ticket 9]
(jeu `../donnees-test-cassini/`) :

1. `gares-2154.csv` ouvert (`layer.add`, `crs` = `EPSG:2154`) et sa zone tampon de 500 m
   (`analysis.buffer`). Choisissez `analysis.intersect` : `layer_id` et
   `overlay_layer_id` sont deux listes de couches. Gares en première, zone tampon en
   seconde : une couche de 8 entités apparaît. Les deux mêmes couches donnent
   `analysis.bad_params`.
2. `analysis.select_by_attribute` : `layer_id` est une liste de couches, `field` la liste
   des champs de la couche choisie (elle change avec la couche), `operator` une liste
   (`eq`, `ne`, `lt`, `lte`, `gt`, `gte`, `contains`, `begins_with`). `name` +
   `begins_with` + `A` rend une couche des gares dont le nom commence par A ; une valeur
   sans correspondance rend une couche vide (0 entité), sans erreur.
3. Sonde sous le vrai QGIS : `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat"
   qgis-plugin/tests/probe_intersect_select.py` doit finir par `RÉSULTAT : OK`.

Recette manuelle de `analysis.area` [ticket 22] (une couche de polygones) :

1. `analysis.area` : `layer_id` est une liste de couches de polygones, `unit` une liste (`m2` ou `ha`).
   La couche nouvelle porte un champ `area_m2` ou `area_ha` (nom fixe, qui porte l'unité) ; l'original ne
   bouge pas. Une couche de lignes ou de points donne `analysis.bad_params`, un raster `layer.not_vector`.
2. Un carré de 100 m de côté en Lambert-93 vaut 10 000 en `m2` et 1 en `ha`. La formule est plane et fixe
   (`area($geometry)`, divisée par 10 000 pour les hectares) : elle ne dépend pas de l'ellipsoïde du projet.
3. Une couche en degrés est mesurée dans le système en mètres que choisit le noyau, sans refus ; le résumé
   le dit (« calculée en EPSG:2154 »). Un champ du même nom déjà présent est remplacé, une entité sans
   géométrie garde une surface vide.
4. Enchaînement : `analysis.area` puis `analysis.select_by_attribute` sur `area_m2` avec `gt 2500` ne garde que
   les entités de plus de 2 500 m².
5. Sonde sous QGIS 3.44 : `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat"
   qgis-plugin/tests/probe_area.py` doit finir par `VERDICT : OK`.

Recette manuelle de `analysis.difference` [ticket 21] (deux couches de polygones) :

1. `analysis.difference` : `layer_id` et `overlay_layer_id` sont deux listes de couches. La couche
   nouvelle garde les entités de la première privées des parties que la seconde recouvre ; les deux
   originaux ne bougent pas. Les deux mêmes couches donnent `analysis.bad_params`, un raster
   `layer.not_vector`.
2. Un recouvrement total rend une couche vide (0 entité), ajoutée au projet et nommée dans le résumé ;
   un masque disjoint rend une copie de la première couche.
3. Seuls les champs de la première couche sont gardés (aucun de la seconde) ; la colonne `fid` est
   renumérotée par QGIS.
4. Sonde sous QGIS 3.44 : `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat"
   qgis-plugin/tests/probe_difference.py` doit finir par `VERDICT : OK`.

Recette manuelle de `analysis.count_points_in_polygon` [ticket 10.2] (jeu `../donnees-test-cassini/`) :

1. Une couche de polygones (communes ou secteurs) et `gares-2154.csv` ouverts. Choisissez
   `analysis.count_points_in_polygon` : `layer_id` (zones) et `points_layer_id` (points) sont deux
   listes de couches ; `label_field` est une liste des champs de la couche de zones, avec
   une entrée vide (zone alors nommée par son rang) ; `weight_field` est une liste des champs
   de la couche de points, avec une entrée vide (pas de pondération) ; un champ non numérique est refusé au lancement.
2. Lancez : une couche des zones avec un champ `NUMPOINTS` apparaît, et `rows` donne un décompte
   par zone (0 pour une zone sans gare), unité « points ». Avec `weight_field`, chaque ligne ajoute
   `weighted_sum`. Au-delà de 100 zones, `rows` en garde 100 et `truncated` est vrai, la couche
   les garde toutes.
3. Les deux mêmes couches, des points donnés comme zones, ou un `weight_field` non numérique,
   donnent `analysis.bad_params`.
4. Sonde sous le vrai QGIS : `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat"
   qgis-plugin/tests/probe_count_points_in_polygon.py` doit finir par `RÉSULTAT : OK`.

Recette manuelle de `analysis.statistics_by_category` [ticket 11, epic 10] (jeu `../donnees-test-cassini/`) :

1. Une couche (communes, parcelles) ouverte. Choisissez `analysis.statistics_by_category` : `layer_id` est une
   liste de couches, `category_field` la liste des champs de la couche choisie, `sum_field` une liste des mêmes
   champs avec une entrée vide (pas de somme) ; un champ non numérique est refusé au lancement
   (`analysis.bad_params`, aucun fichier écrit).
2. Lancez : un fichier `.csv` apparaît dans le dossier de travail, à côté du projet, sans géométrie ; il n'est
   pas ajouté à la carte. `rows` donne un décompte par catégorie (unité « entités ») et, avec `sum_field`,
   une `sum` sans unité ; les entités à valeur nulle sont comptées et valent 0 dans la somme. Une catégorie vide
   est nommée par son rang. Au-delà de 100 catégories, `rows` en garde 100 et `truncated` est vrai, le fichier les
   garde toutes.
3. Sonde sous le vrai QGIS : `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat"
   qgis-plugin/tests/probe_statistics_by_category.py` doit finir par `RÉSULTAT : OK`. L'algorithme est
   `qgis:statisticsbycategories` (fournisseur « qgis » du module Processing, pas `native:`) ; il est annoncé
   seulement si ce fournisseur est chargé (AD-25).

Recette manuelle de `analysis.distance_matrix` [ticket 36, epic 10] (jeu `../donnees-test-cassini/`) :

1. Deux couches de points ouvertes (par exemple les gares et les écoles). Choisissez `analysis.distance_matrix` :
   `layer_id` et `target_layer_id` sont des listes de couches, `label_field` et `target_label_field` les listes
   des champs de chaque couche (le champ qui nomme les entités dans le tableau, obligatoire), `neighbors` un
   nombre facultatif. Une couche de lignes, de polygones ou de multipoints est refusée au lancement
   (`analysis.bad_params`, aucun fichier écrit).
2. Lancez : un fichier `.csv` apparaît dans le dossier de travail, à côté du projet, avec les colonnes `InputID`,
   `TargetID` et `Distance` (mètres), une ligne par paire ; il n'est pas ajouté à la carte. `rows` donne les
   100 premières paires, départ après départ, la cible la plus proche d'abord ; le fichier garde toutes les paires.
   Avec `neighbors`, seules les cibles les plus proches de chaque départ restent, même à égale distance.
3. Deux couches de plus de 100 000 paires au total (par exemple 400 x 300) sans `neighbors` : refus avant tout
   calcul, le message demande le nombre de voisins.
4. Une couche de départ en degrés (WGS84) : les distances sont calculées dans le système en mètres que choisit le
   noyau (`work_epsg`) et sont en mètres.
5. Sonde sous le vrai QGIS : `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat"
   qgis-plugin/tests/probe_distance_matrix.py` doit finir par `RÉSULTAT : OK`. L'algorithme est
   `qgis:distancematrix` (fournisseur « qgis » du module Processing, pas `native:`) ; la commande est annoncée
   seulement si ce fournisseur est chargé (AD-25).

Recette manuelle de `analysis.sum_line_lengths` [ticket 11, epic 10] :

1. Une couche de polygones (communes) et une couche de lignes (routes) ouvertes. Choisissez
   `analysis.sum_line_lengths` : `layer_id` (polygones) et `lines_layer_id` (lignes) sont deux listes de couches,
   `label_field` une liste des champs des polygones avec une entrée vide, `unit` une liste (`m`, `km`).
2. Lancez : une couche des polygones avec un champ `length_m` apparaît, et `rows` donne la longueur des lignes
   contenues dans chaque polygone (une ligne qui sort du polygone n'est comptée que pour sa partie intérieure ;
   0 pour un polygone sans ligne). En `km`, les valeurs de `rows` sont divisées par 1000 ; la couche garde les mètres.
   Polygones en degrés : le noyau remplit `work_epsg` et les longueurs sont en mètres (pas de saisie).
3. Une couche de points à la place des lignes, ou la même couche deux fois, donne `analysis.bad_params`.
4. Sonde sous le vrai QGIS : `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat"
   qgis-plugin/tests/probe_sum_line_lengths.py` doit finir par `RÉSULTAT : OK`, avec le cas en degrés.

Recette manuelle de `network.shortest_path` [ticket 13] (même réseau et même contrat de réseau que
l'isochrone ; `fixtures/reseau-grille-2154.geojson` pour l'essai) :

1. Ouvrez la grille de rues (couche de lignes en Lambert-93). Choisissez `network.shortest_path` :
   `layer_id` et `mode` sont des listes, `start` et `end` se saisissent en `{x, y, epsg}` (ou se
   reprennent d'une étape précédente par `step:k`) ; aucun champ `out`.
2. Départ `{652100, 6850100, 2154}`, arrivée `{652400, 6850400, 2154}`, `walk` : une couche d'une
   ligne apparaît, le résultat rend `length` = 600 m et `duration` = 432 s (7 min 12 s) ; en `car`, 43,2 s.
3. Un point à plus de 100 m du réseau (ou de `network.tolerance`) : `analysis.origin_off_network`, dont
   le message dit si c'est le départ ou l'arrivée. Deux points qu'aucun chemin ne relie (réseau coupé, sens
   interdit, points confondus) : `analysis.no_path`. Aucun fichier dans ces cas.
4. Réseau en degrés : le noyau remplit `work_epsg`, le chemin est calculé en mètres (longueur en `m`).
5. Sonde sous le vrai QGIS : `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat"
   qgis-plugin/tests/probe_shortest_path.py` doit finir par `VERDICT OK`. Constats consignés : le coût
   `TRAVEL_COST` de `native:shortestpathpointtopoint` est en heures (stratégie « plus rapide »), un
   chemin introuvable fait échouer l'algorithme (jamais une couche vide), un point lointain est accroché
   au nœud le plus proche sans tolérance (d'où la garde d'accrochage avant lancement).

Recette manuelle de `network.prepare` [ticket 14] (chemins bruts : extrémités disjointes, croisements sans
nœud, doublons ; la chaîne n'emploie que des algorithmes `native:`) :

1. Ouvrez une couche de lignes brutes en Lambert-93. Choisissez `network.prepare` : `layer_id` est une liste,
   `tolerance` est facultative (1 m si vous n'en donnez pas, écrit par le noyau) ; aucun champ `out`.
2. Une couche apparaît : extrémités proches accrochées, lignes découpées à chaque croisement, doublons (même à
   l'envers) et géométries nulles retirés. `analysis.isochrone` et `network.shortest_path` la lisent telle quelle,
   là où la couche brute donnait une isochrone vide ou `analysis.no_path`.
3. Des extrémités plus éloignées que la tolérance ne sont pas reliées (la couche est rendue sans erreur).
4. Couche en degrés : le noyau remplit `work_epsg`, l'accrochage se mesure en mètres, la couche rendue reste dans
   le système de la couche. Polygones ou points : `analysis.bad_params`, aucun fichier.
5. Sonde sous le vrai QGIS : `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat"
   qgis-plugin/tests/probe_prepare.py` doit finir par `VERDICT OK`. Constats consignés : `native:snapgeometries`
   avec `BEHAVIOR` 4 (extrémités seules, nœuds d'abord) contre elle-même, `native:splitwithlines` de la couche
   sur elle-même, `native:removenullgeometries`, `native:deleteduplicategeometries` (égalité topologique).

Recette manuelle de `analysis.isochrone` [ticket 11] (réseau apporté par l'utilisateur ;
`fixtures/reseau-grille-2154.geojson` pour l'essai) :

1. Ouvrez la grille de rues (couche de lignes en Lambert-93). Choisissez `analysis.isochrone` :
   `layer_id` est une liste de couches, `mode` une liste (`walk`, `car`), `origin` et
   `duration` se saisissent en `{x, y, epsg}` et `{value, unit}` ; aucun champ `out`.
2. Origine `{652500, 6850500, 2154}`, `walk`, 3 min : une couche d'un polygone apparaît,
   losange dont l'emprise fait environ 500 m sur 500 m autour de l'origine. En `car`, le polygone est plus grand
   (toute la grille). `{180, "s"}` donne le même résultat que 3 min.
3. Une couche de points ou de polygones : `analysis.bad_params` (choisir une couche de
   lignes). Un réseau en degrés : `analysis.crs_not_metric`. Une origine à plus de 100 m du
   réseau : `analysis.origin_off_network`. Aucun fichier dans ces trois cas.
4. L'enveloppe convexe surestime la zone sur un réseau en étoile ou coupé par une rivière
   (limite assumée au MVP).
5. Sonde sous le vrai QGIS : `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat"
   qgis-plugin/tests/probe_isochrone.py` doit finir par `RÉSULTAT : OK`.
6. Mesure sur un vrai réseau routier hors dépôt (extrait OpenStreetMap de la commune de
   Villeneuve-le-Roi, 11 699 tronçons, Lambert-93, `../donnees-test-cassini/`), origine à
   une gare (13,9 m du réseau), 2026-10-17, QGIS 3.44.15. `walk` 10 min : un polygone,
   emprise d'environ 1,3 km sur 1,5 km, 1,4 km² (un disque de 833 m ferait 2,2 km²), pour
   environ 40 km de tronçons atteints. `car` 5 min : un polygone, emprise d'environ 6 km sur
   6 km, 26 km² pour environ 1 080 km de tronçons atteints. Trois origines (trois gares)
   donnent des résultats du même ordre. Calcul d'environ 2 s. Une tolérance topologique de 0, 1, 2, 5 ou 10 m change l'aire de
   l'enveloppe de moins de 2 % pour la gare principale (marche comme voiture) et de 3 % à 9 %
   pour la gare de triage (marche, 0 m contre 5 m ; zone de voies ferrées où des nœuds ne se
   rejoignent pas) : aucun écart ne rend le polygone trop petit ni troué, l'enveloppe étant
   convexe. `TOLERANCE: 0` est conservée ; un gain de quelques pour cent ne justifie pas
   de lier des tronçons qui ne se touchent pas. Un réseau aux nœuds franchement décalés
   reste à éprouver. L'origine doit être à moins de 100 m du
   réseau : les 8 gares de l'extrait en sont à 2 m à 17 m.

Recette manuelle de `layout.export_atlas` [ticket 15] (trois zones, ou toute couche vecteur) :

1. `layout.export_atlas` : `title` et `coverage_layer_id` (liste des couches vecteur) sont obligatoires,
   `label_field` (liste des champs de la couche de couverture) est facultatif ; le fichier `out` est nommé par
   le noyau, le panneau ne l'affiche pas.
2. Avec une couche de trois entités : un seul PDF de trois pages apparaît dans le dossier de travail, une page par
   entité, centrée sur elle, avec le titre (suivi de la valeur de `label_field` : « Atlas des zones — Bravo »),
   la légende, la barre d'échelle, la flèche du nord et la ligne « Sources ». L'entité est entourée de son terrain
   (20 % de son étendue de chaque côté) ; une petite entité (parcelle, bâti) est montrée au moins à 1:5 000 ; la
   barre d'échelle est recalculée à chaque page, en mètres, entière sous la carte (« 0 100 200 m » à 1:5 000).
3. Ajoutez une couche XYZ (fond OpenStreetMap) et laissez-la cochée : l'atlas et `layout.export_pdf` ne la
   dessinent pas, la nomment dans leur résumé (« couches distantes écartées : … ») et n'ouvrent aucune connexion
   réseau. Si toutes les couches cochées sont distantes : `layout.empty`, aucun fichier.
4. Une couche de couverture sans entité : `layer.empty`. Un champ absent de la couche : `analysis.unknown_field`.
   Dans tous les cas, le projet ne garde aucune mise en page (celle de l'atlas n'y est que le temps du calcul).
5. Légende d'un atlas [bogue 24] : chaque page ne cite que ce qu'elle dessine. Quand la légende est trop longue,
   elle se replie en texte plus petit et en colonnes, ses libellés coupés à la largeur d'une colonne, mais chaque couche y garde toutes ses classes : une couche
   catégorisée figure sur une page par les classes que cette page dessine, même si sa première classe n'y est
   pas, et une image en couleurs (RVB) garde « Rouge », « Vert », « Bleu ». L'export simple, lui, replie toujours
   chaque couche sur une ligne (un symbole et son nom ; l'image RVB sur son seul nom).
6. Sonde sous QGIS 3.44 : `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat"
   qgis-plugin/tests/probe_atlas.py` doit finir par `RÉSULTAT : OK` ; de même `probe_atlas_framing.py` (cadrage
   et barre d'échelle page par page sur un fond d'image, puis un PDF de quatre pages dont le chemin est imprimé,
   à regarder).

Recette manuelle de `layout.export_pdf` [ticket 12] (jeu `../donnees-test-cassini/`) :

1. Ouvrez `projet-test-villeneuve.qgz`. Choisissez `layout.export_pdf` : les champs sont
   `title` et, facultatifs, `scale`, `page_size`, `orientation`, `grid`, `header` et `footer` (le fichier `out`
   est nommé par le noyau, le panneau ne l'affiche pas).
2. Lancez avec un titre : un PDF A4 paysage apparaît dans le dossier de travail ; ouvert
   dans un lecteur, il montre le titre, la carte des couches visibles, la légende, la barre
   d'échelle, la flèche du nord et la ligne « Sources » (noms de fichiers, jamais de chemin).
3. Décochez toutes les couches puis relancez : `layout.empty`, aucun fichier. Un titre blanc
   donne `layout.bad_params`. Le projet ne gagne aucune mise en page.
4. Échelle [ticket 5.38] : déplacez la carte de QGIS sur un quartier, puis lancez avec
   `scale` 25000. Le PDF est centré sur ce que montre la carte de QGIS, la barre d'échelle
   correspond au 1:25 000 et le journal dit « exportée en PDF au 1:25 000 ». `scale` 99 ou
   100000001 donne `registry.invalid_params`, sans fichier. Sans `scale`, le cadrage reste
   l'emprise des couches visibles. Imprimé à 100 %, 1 cm sur la carte vaut 250 m.
   Le journal garde le centre employé (`center`, dans le système du projet) : déplacez la
   carte de QGIS ailleurs puis rejouez, le PDF rejoué montre le même endroit et le rejeu
   reste `identical: true`. Le champ `center` n'est rempli que par le noyau, au rejeu : le
   formulaire ne le montre pas. Le projet doit avoir un système à code EPSG, sinon
   `layout.bad_params`.
5. Cadre vide : déplacez la carte de QGIS loin de toute donnée, puis lancez avec `scale`
   25000 : `layout.empty` (« déplacez la vue de QGIS sur les données »), aucun fichier.
6. Format, orientation et carroyage [epic 11, entrée 11] : `page_size` vaut `a4` (défaut),
   `a3`, `a2`, `a1` ou `a0`, `orientation` vaut `landscape` (défaut) ou `portrait`. Le
   paysage garde sa mise en page, en proportion de la page ; le portrait a la sienne : la carte sur toute la largeur
   (190 × 190 mm en A4), la barre d'échelle et la légende sous la carte, côte à côte, les
   sources en bas (sonde `tests/probe_layout_portrait.py`). `grid` pose une grille sur la
   carte, à saisir en JSON : `{"kind": "projected", "epsg": 32631, "interval": {"value": 1,
   "unit": "km"}}` trace un carroyage UTM 31 N au kilomètre (étiquettes en décimal),
   `{"kind": "degrees", "interval": {"value": 0.01, "unit": "deg"}}` un
   graticule WGS84 de 0,01° (`gon` accepté, 1 gon = 0,9°). Les étiquettes sont en décimal,
   à gauche et en bas de la carte. Un pas trop fin pour la carte (1 km sur 60 km en A4) garde
   toutes ses lignes, en trait gris fin, mais seule une ligne sur N (2, 5, 10…) porte sa
   coordonnée, et le résultat porte un avertissement (`warnings`) qui le dit. Un `epsg` inconnu de QGIS donne `data.unknown_crs`, un
   système géographique en `projected` ou plus de 200 lignes par axe sur la carte
   `layout.bad_params`, sans fichier. Sans ces paramètres, le PDF reste une A4 paysage sans
   grille, et un journal d'avant rejoue à l'identique.
6 bis. Carroyage MGRS, en-tête, pied de page et sources détaillées [epic 10, entrée 31] : `grid`
   `{"kind": "mgrs", "interval": {"value": 1, "unit": "km"}}` (1, 10 ou 100 km) trace le
   quadrillage UTM étiqueté par les deux chiffres du kilomètre (aucune étiquette à 100 km, ni
   au-delà de 60 lignes sur un côté) et pose au coin bas droit de la carte le cadre « Carrés de
   100 km : 32T KR, … » ; la zone et les carrés sont posés par le noyau d'après l'emprise du
   projet (journal : `grid.epsg`, `grid.squares`), un projet sans emprise donne
   `layout.no_extent`. `header` et `footer` (une ligne, 120 caractères au plus) s'impriment
   centrés en haut et en bas de la page. La ligne des sources dit pour chaque fichier sa taille
   de cellule (raster en mètres) et sa date (« fichier du … » ou « données du … » d'après les
   métadonnées) ; une sortie de Cassini n'a pas de date. Sonde :
   `qgis-plugin/tests/probe_mgrs_layout.py` (Annecy, A3, puis rejeu).
7. Sonde sous le vrai QGIS : `"C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat"
   qgis-plugin/tests/probe_layout_export.py` doit finir par `RÉSULTAT : OK` (elle exporte
   aussi au 1:25 000 et relit l'échelle, repasse le centre en EPSG:4326 pour éprouver la
   reprojection réelle, vérifie qu'un cadre vide est refusé, et qu'un export A3 paysage
   carroyé UTM au kilomètre a la page A3 et la grille).

Recette manuelle de la saisie en langage naturel et du plan [ticket 6] (QGIS 3.44, jeu
`../donnees-test-cassini/`, un modèle GGUF dans le dossier des modèles : sans choix
dans Réglages, le premier utilisable est pris) :

1. Ouvrez `projet-test-villeneuve.qgz` : la saisie est active. Écrivez la phrase de démo
   « Trouve les parcelles constructibles du PLU à moins de 500 m d'une gare à
   Villeneuve-le-Roi et sors-moi la carte en PDF. » ; Maj+Entrée saute une ligne, Entrée
   envoie. Pendant la génération, la barre d'attente et « Je prépare un plan… » s'affichent,
   la saisie et le mode expert sont grisés, aucun bouton Arrêter (la composition n'est pas
   annulable). La première demande peut prendre plusieurs minutes.
2. « Voici ce que je propose. » et les étapes numérotées (description du registre, « En
   attente ») ; « Détails techniques » montre les paramètres, sans chemin absolu.
3. Valider le plan : le marqueur ▶ suit l'étape en cours, le journal ajoute une ligne par
   étape, chacune finit en « Terminée » ; le résultat dit « Plan exécuté : n étapes
   terminées. » et la saisie est rendue.
4. Nouvelle demande, puis Refuser : « Plan refusé. Reformulez votre demande. », saisie rendue.
5. Une demande qui nomme une couche absente (« les pharmacies ») : la question du modèle
   s'affiche comme une réplique, sans Valider ; on répond par une nouvelle demande.
6. Arrêter : pendant une étape annulable (une analyse longue), Arrêter envoie
   `request.cancel` ; l'étape et sa ligne passent à « Annulée ». Pendant une étape non
   annulable, Arrêter est grisé avec « Arrêt impossible : cette étape ne peut pas être
   interrompue. »
7. Sans modèle dans le dossier : « La demande n'a pas abouti (ai.no_model) : … », saisie rendue.

Recette manuelle du choix du modèle [ticket 14] (QGIS 3.44, même jeu, deux modèles dans
le dossier des modèles, par exemple `Qwen3.5-9B-Q4_K_M.gguf` et `ajuste.modele.json`) :

1. Réglages (engrenage) : sous « Modèle », la liste montre chaque modèle par son nom de
   fichier et sa taille (« Qwen3.5-9B-Q4_K_M.gguf (5,6 Go) »), jamais un dossier ni un
   chemin. Sans choix mémorisé, le premier utilisable est sélectionné.
2. Choisissez le second, fermez les Réglages, envoyez une demande : le plan est composé par
   ce modèle (la première demande après un changement recharge le modèle, donc plus lente).
3. Fermez puis rouvrez QGIS : Réglages montre toujours le second modèle, et la demande part
   avec lui.
4. Retirez le modèle choisi du dossier, puis ouvrez Réglages : le choix est oublié, le premier
   modèle restant est sélectionné.
5. Une déclaration illisible ou qui nomme un GGUF absent est listée grisée, avec sa raison
   (« … — indisponible : fichier manquant : base.gguf ») ; on ne peut pas la choisir.
6. Dossier des modèles vide : liste grisée, « Aucun modèle utilisable dans le dossier des
   modèles. » ; `CASSINI_MODELS` vers un dossier absent : liste grisée, message du noyau et
   code `models.no_folder`, le dossier remplacé par « (dossier des modèles) ».
7. Réglages, English : le libellé devient « Model », les tailles « 5.6 GB ».

Recette manuelle du journal explicite [ticket 13] (QGIS 3.44, même jeu, même modèle) :

1. Phrase de démo, puis Valider le plan. Le résultat dit « Plan exécuté. Étapes
   terminées : n. », suivi d'une phrase par étape, par exemple « 2. Zone tampon de 500 m
   autour de Gares : nouvelle couche Tampon, 8 entités. » et, pour l'export, « Carte « … »
   exportée en PDF : fichier 4-layout.export_pdf.pdf, 1 page. » : des noms de couches,
   jamais un identifiant QGIS, un code ni un chemin absolu.
2. Cliquez sur chaque ligne du journal : la zone Résultat affiche la phrase de cette
   étape ; « Détails techniques » montre ses paramètres et son résultat bruts, chemins
   masqués (`…/nom`). Une référence à une étape précédente s'affiche par le nom de la
   couche qu'elle a rendue.
3. Cliquez sur une étape du plan : même phrase. Entrée sur une ligne choisie au clavier
   fait de même.
4. Plan en erreur (par exemple une couche retirée du projet entre la proposition et la
   validation) : un clic sur une étape finie donne sa phrase, un clic sur l'étape fautive
   donne « Étape n en erreur (code) : message », une étape jamais lancée donne son libellé
   et « En attente ».
5. Mode expert : lancez `analysis.buffer` ; le résultat donne la même phrase qu'au clic
   sur sa ligne du journal. Tout nouvel événement (une autre commande, une demande)
   efface le détail cliqué et remet le dernier résultat.
6. Réglages, English : la phrase affichée passe en anglais (« Buffer of 500 m around
   Gares: new layer Tampon, 8 features. »), le détail cliqué reste affiché.

Recette manuelle de l'IA externe [ticket 5.26] (QGIS 3.44, même jeu, `cassini mcp` branché
sur un client MCP, par exemple ChatGPT pour ordinateur) :

1. Réglages : « Autoriser une IA externe » est décoché à chaque ouverture de QGIS. Cochez-le :
   le bandeau « Une IA externe peut agir sur ce projet. » apparaît avec **Couper**.
2. Depuis le client MCP, demandez la description d'une couche : une ligne « IA externe ·
   Décrit une couche. » passe de « En cours… » à « Terminée », avec sa durée ; un clic dessus
   montre la commande, ses paramètres et son résultat, sans chemin absolu. Pendant l'appel, la
   saisie, Envoyer, Lancer, Valider le plan et Refuser sont grisés : « L'IA externe
   travaille. »
3. Lancez par l'IA externe une analyse longue : **Arrêter** dans le bandeau l'annule (ligne
   « Annulée ») ; sur une commande non annulable, Arrêter est grisé avec sa raison.
4. Cochez « Me demander avant chaque appel » : chaque appel affiche une question avec
   **Autoriser** / **Refuser**, sans fenêtre. Refuser : l'IA externe reçoit un refus, rien n'est
   exécuté. Sans réponse pendant deux minutes, la question disparaît (refus). La case est
   retenue après redémarrage de QGIS, l'interrupteur non.
5. Ouvrez le même utilisateur dans une seconde session QGIS et cochez l'interrupteur : il reste
   éteint et grisé, « Une autre session QGIS accepte déjà l'IA externe. » ; il redevient
   cliquable à la prochaine ouverture des Réglages.
6. **Couper** : le bandeau disparaît, le client MCP reçoit une erreur claire. Relancez le noyau
   pendant un appel : l'interrupteur est éteint, la ligne en cours passe à « Annulée ».

Contrôle manuel : charger l'extension, ouvrir un projet, voir les deux versions,
fermer QGIS et vérifier qu'aucun `cassini` ne reste dans le gestionnaire des
tâches.

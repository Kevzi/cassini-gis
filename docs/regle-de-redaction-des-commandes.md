# Règle de rédaction des commandes

Comment écrire la description et les schémas d'une commande du registre pour que
l'IA locale en tire des plans corrects. Les règles viennent des essais de l'epic 8
(`_bmad-output/initiative-cassini-mvp/epic-epreuve-du-modele-local/verdict-epreuve-du-modele-local.md`,
section « Ce que l'epic 2 en retient »).

Les règles 1 et 2 sont **contrôlées** par `Registry::check_contract()`
(`core/src/contract.rs`) ; les règles 3 à 11 sont **écrites, pas vérifiées**.

## Contrôlé par le registre

1. **Contrat complet.** Chaque commande déclare : un id `domaine.verbe` en anglais
   snake_case, une description française et une anglaise, où elle s'exécute
   (`core` ou `qgis`), si elle est annulable, au moins un test (par son nom), et des
   schémas engendrés en JSON Schema 2020-12. Rien n'a de valeur par défaut.
2. **Pas de collection de géométries sans borne** (AD-8) : tout tableau de
   géométries dans un schéma porte un `maxItems`.

## Écrit, non vérifié

3. **Des exemples, centrés sur les chaînes à plusieurs étapes.** Les exemples
   phrase-plan valent plus que tout le reste (3 à 4 phrases gagnées en 8.5). On
   garde un petit jeu d'exemples avec le catalogue.
4. **Les champs de catégorie portent des valeurs d'exemple** (`values`, 12 au
   plus). Sans elles, le modèle invente la valeur du filtre (`constructible` au
   lieu de `U` ou `AUc`).
5. **Aucune mesure nue.** Une distance, une hauteur ou un rayon est
   `{value, unit}` ; une coordonnée est `{x, y, epsg}`. Une coordonnée WGS84 pour
   le terrain se refuse.
6. **Aucun chemin ni nom de sortie saisi dans les paramètres** (AD-10). Seule
   `layer.add` reçoit un chemin d'entrée relatif. Une commande qui produit un
   fichier déclare un paramètre `out` (`#[serde(default)]`, `.output_params(&["out"])`),
   que **le noyau remplit** : le modèle et l'utilisateur ne le donnent jamais, et le
   panneau ne l'affiche pas. Une sortie de type couche déclare aussi
   `.output_ext(".gpkg")` (défaut `.out`), sans quoi QGIS écrirait un autre fichier
   que celui que le noyau nettoie à l'annulation.
7. **Une option facultative n'est posée que si la phrase la demande.** Les étapes
   et filtres en trop sont la première cause d'erreur.
8. **Descriptions en français et en anglais.** La mesure porte sur des phrases
   françaises : l'anglais n'est pas établi.
9. **Une seule forme de référence entre étapes : `step:k`.** C'est la seule que le
   modèle écrit et que le plan affiche. Le journal la traduit en repère `out:k.n`
   (AD-11) : forme interne, jamais écrite par le modèle ni par l'utilisateur. Ce
   n'est plus « provisoire » (réconciliation du 2026-12-01).
10. **Unités.** 500 m et 0,5 km ne donnent pas le même plan pour un comparateur
    strict. Le harnais de mesure de l'epic 8 ramène m et km en mètres, s et min
    en secondes avant de comparer (`canonical`, entrée 8.3) ; le noyau, lui, ne
    convertit aucune unité : un paramètre garde celle que le modèle a écrite.
11. **Ergonomie du panneau : jamais de saisie libre pour ce qui existe déjà.**
    Un paramètre qui désigne quelque chose que l'utilisateur a déjà (une couche,
    un fichier, un champ, une valeur connue) se choisit, il ne se tape pas.
    Le panneau reconnaît le **nom** du paramètre (`form.py`) : `layer_id` ou
    `*_layer_id` donne la liste déroulante des couches du projet, `path` ou
    `*_path` donne un champ avec bouton Parcourir, une énumération donne une
    liste. Une commande nouvelle **reprend ces noms** ; si elle introduit une
    notion nouvelle (champ d'une couche, valeur d'un attribut…), elle ajoute en
    même temps le composant de choix correspondant, avec son test, dans la même
    entrée. Un champ JSON brut n'est qu'un dernier recours.

    Noms reconnus à ce jour : `layer_id` / `*_layer_id` (couche, liste déroulante),
    `path` / `*_path` (fichier), `field` / `*_field` (champ d'une couche : liste
    déroulante des champs de la couche choisie dans `layer_id`, relue quand cette
    couche change), énumération plate (liste ; ex. `mode` de `analysis.isochrone`, `walk` ou `car`). Une énumération destinée à une liste ne
    porte **pas** de commentaire par variante dans le code Rust, sinon schemars la rend
    en `oneOf` et le panneau retombe sur un champ JSON brut ; elle est mise en ligne
    avec `#[schemars(inline)]` pour ne pas passer par un `$ref`. Un filtre se compose de
    paramètres séparés (champ, opérateur, valeur), jamais d'une expression (AD-22).

    Reste à faire (suite de l'isochrone) : l'origine d'`analysis.isochrone` se saisit en
    coordonnées `{x, y, epsg}`, faute de sélecteur de point sur la carte ; ce sélecteur est un
    composant de choix à ajouter au panneau, avec son test.

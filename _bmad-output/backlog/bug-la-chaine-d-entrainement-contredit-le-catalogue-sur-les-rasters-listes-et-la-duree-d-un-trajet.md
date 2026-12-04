---
id: 19
type: bug
title: "La chaîne d'entraînement contredit le catalogue : elle écarte l'ouverture d'un GeoTIFF listé et apprend à refuser la durée d'un trajet"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: medium
severity: P2
---

# La chaîne d'entraînement contredit le catalogue : elle écarte l'ouverture d'un GeoTIFF listé et apprend à refuser la durée d'un trajet

## Description

Le générateur d'exemples d'entraînement se trompe sur deux points que le catalogue sait faire. D'abord, sa vérification d'un exemple écarte tout `layer.add` qui ouvre un GeoTIFF listé dans `unloaded_files` mais pas encore ouvert. Aucun exemple juste de ce genre ne peut donc entrer dans le jeu, alors que le panneau montre ces fichiers au modèle depuis le bug 11. Ensuite, une branche de la famille de refus apprend au modèle à répondre « aucune commande ne calcule la durée d'un trajet ». Or `network.shortest_path` rend cette durée en secondes, et sa propre famille d'exemples l'enseigne sur la même sorte de demande. Le modèle apprend ainsi deux réponses opposées. Il faut que le prochain réentraînement n'apprenne ni l'un ni l'autre défaut.

## Reproduction

1. Exemple d'entraînement : un inventaire dont `unloaded_files` contient `{"path": "donnees/mnt_nord.tif", "kind": "raster"}`, la phrase « Ouvre le MNT nord », le plan attendu `layer.add` avec `{"raster": "donnees/mnt_nord.tif"}`.
2. La vérification d'un exemple du générateur le rejette : « étape 1 : raster absent « "donnees/mnt_nord.tif" » ». Elle n'accepte un paramètre `raster` hors des rasters ouverts que pour `data.convert_raster`.
3. Attendu : l'exemple est accepté, comme l'est déjà `layer.add` avec `path` sur un fichier vecteur listé.
4. Famille `refus_fonction_absente`, branche de la durée de trajet : l'inventaire porte un réseau routier, la phrase nomme deux points en Lambert-93 (« Calcule la durée de parcours par la route entre … et … »). L'attendu est le refus « Aucune commande du catalogue ne calcule la durée d'un trajet entre deux points. »
5. La famille du plus court chemin pose le même genre d'inventaire et de points, et attend un plan `network.shortest_path`. La description de cette commande dit qu'elle « rend la longueur du chemin en mètres et sa durée en secondes ».
6. Le contrôle qui détecte un refus devenu faux ne le voit pas : il cherche le mot `travel_time` dans les identifiants du registre, et la commande s'appelle `network.shortest_path`.

Constat par lecture du code au commit `5119490`.

## Cause Hypothesis

La vérification des rasters a été écrite quand un paramètre `raster` désignait toujours un raster ouvert. `layer.add` par `raster` et l'affichage des fichiers non ouverts (bug 11) sont venus ensuite, sans qu'on l'élargisse. Le refus de la durée de trajet date d'avant `network.shortest_path`. Les mots-clés qui le gardent ne correspondent pas à l'identifiant de la commande arrivée depuis.

## Acceptance Criteria

1. **Un exemple qui ouvre un GeoTIFF listé est accepté**
   **Given** un inventaire dont `unloaded_files` liste un raster non ouvert
   **When** le plan attendu est `layer.add` avec ce chemin en `raster`
   **Then** la vérification d'un exemple l'accepte ; un chemin `raster` ni ouvert ni listé reste refusé, et les autres commandes qui prennent un `raster` gardent leur règle
2. **La durée d'un trajet n'est plus apprise comme un refus**
   **Given** la famille de refus des fonctions absentes
   **When** le jeu est engendré
   **Then** aucune phrase ne demande la durée d'un trajet avec un refus pour attendu. Une telle demande reçoit la même réponse que dans la famille du plus court chemin : le plan `network.shortest_path` quand le réseau et les deux points sont là, une question sinon
3. **Le contrôle des refus devenus faux voit ce cas**
   **Given** un refus du générateur qui dit qu'une fonction manque
   **When** une commande du registre fait cette fonction
   **Then** le test des refus devenus faux échoue en nommant la commande ; sur le code actuel, le test renforcé échoue sur la durée de trajet en nommant `network.shortest_path`
4. **Le jeu reste reproductible**
   **Given** la commande de régénération du jeu (graine 1, 8 600 exemples)
   **When** elle tourne deux fois
   **Then** les deux fichiers sont identiques, et le résumé par famille ne montre aucune famille vide
5. **Les tests couvrent la condition trouvée et corrigée**
   **Given** les suites de `cassini-training` et les barres sans modèle de `ai/tests`
   **When** elles tournent
   **Then** un test qui échoue sur le défaut et passe avec la correction couvre chacun des critères 1 à 3, et les barres sans modèle restent vertes
6. **Ou : aucun changement n'est nécessaire, avec la preuve**
   **Given** la reproduction
   **When** elle est jouée sur le code actuel
   **Then** l'exemple de l'étape 1 est accepté et aucun refus de durée n'est engendré, avec la preuve dans Notes. Ceci remplace les critères 1 à 5

## Boundaries

- Rien ne change dans le produit : noyau, extension, prompt et modèle installé. L'effet n'arrive qu'au prochain réentraînement, prévu avec la famille « ouvrir un fichier listé » (point 13 de la liste du propriétaire, 2026-12-04).
- Pas de nouvelle famille d'exemples « ouvrir un fichier listé » ici : elle fait l'objet de ce point 13. Ce ticket ne fait que permettre qu'un tel exemple soit accepté.
- Les autres refus de `refus_fonction_absente` ne changent pas. Le retrait de la branche de durée suit la règle déjà suivie pour les branches retirées avant elle : le tirage garde ses issues, pour que le flux du générateur ne bouge pas ailleurs.

## References

- parent — none
- bug d'origine des fichiers non ouverts — _bmad-output/backlog/bug-le-modele-ne-voit-jamais-les-fichiers-poses-a-cote-du-projet.md
- chaîne d'entraînement — docs/entrainement-du-modele.md, « Régénérer le jeu d'exemples »
- catalogue — _bmad-output/initiative-cassini-mvp/spec-cassini-mvp/catalogue-des-commandes.md, `layer.add` et `network.shortest_path`

## Notes

- Note: chemins utiles — vérification d'un exemple dans `training/src/lib.rs` (`validate`), refus dans `training/src/families/refusals.rs` (`NO_TRAVEL_TIME`), mots-clés dans `training/src/families/guards.rs` (`ABSENT_FUNCTIONS`).
- Decision: 2026-12-04 — le propriétaire place ce point (14 de sa liste) après les bugs 17 et 18 ; les deux volets sont regroupés en un ticket, comme il l'a permis.
- Decision: 2026-12-04 — la branche de refus de la durée de trajet est retirée et remplacée : la famille du plus court chemin reçoit des phrases qui demandent une durée (« combien de temps pour aller de … à … ») et attendent `network.shortest_path`.

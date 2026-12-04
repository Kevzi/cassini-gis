---
id: 18
type: bug
title: "`cassini plan` et les mesures du modèle composent sans les fichiers posés à côté du projet ni le garde-fou des fichiers, contrairement au panneau"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: medium
severity: P2
---

# `cassini plan` et les mesures du modèle composent sans les fichiers posés à côté du projet ni le garde-fou des fichiers, contrairement au panneau

## Description

Depuis le bug 11, le panneau montre au modèle les fichiers de données posés à côté du projet et pas encore ouverts (`unloaded_files`). Il change aussi en question du garde-fou un `layer.add` sur un fichier ni montré ni écrit dans la demande. `cassini plan` et les mesures du vrai modèle ne lisent pas ces fichiers. Ils reprennent seulement ce que l'inventaire déclare, sans le filtre, l'ordre ni la borne du panneau, et ils n'appliquent pas ce garde-fou. Une même phrase peut donc donner un plan dans le panneau et un autre dans une mesure. Les comparaisons de modèles faites par ce chemin sont alors faussées. Il faut que `cassini plan` et les mesures composent comme `plan.propose`, sur ces deux points.

## Reproduction

1. Un dossier de projet qui contient `projet.qgz`, et à côté `limites/cantons.geojson`, non ouvert dans QGIS.
2. Dans le panneau, avec le modèle installé : « Ouvre les limites des cantons ». La vue du modèle porte `unloaded_files` avec `limites/cantons.geojson`, et le plan proposé est un `layer.add` sur ce fichier (sonde des fichiers non ouverts du bug 11).
3. En ligne de commande : `cassini plan "Ouvre les limites des cantons" --inventory inventaire.json`, avec l'inventaire du même projet. `cassini plan` n'a aucun moyen de connaître le dossier du projet. Avec un inventaire sans `unloaded_files`, comme le rend `project.inventory`, la vue part sans fichiers, et le modèle ne peut pas désigner le fichier.
4. Un plan du modèle qui ouvre un fichier inventé est rendu tel quel par `cassini plan`. Dans le panneau, il devient une question `"source": "guard"`.
5. Les mesures recopient tel quel le `unloaded_files` de l'inventaire de leur barre, sans le filtre, l'ordre ni la borne de `plan.propose`. Elles notent le plan sans le garde-fou des fichiers.

Constat par lecture du code au commit `4b49dd4`. Le relevé du bug 11 le note déjà comme hors champ.

## Cause Hypothesis

Le bug 11 a branché les fichiers voisins et le garde-fou des fichiers dans la seule proposition du canal (`plan.propose`). La vue de `cassini plan` et celle du banc de mesure sont construites par leur propre appel, comme pour un projet neuf, sans lire les fichiers voisins : elles reprennent seulement ce que l'inventaire déclare. Ni l'une ni l'autre n'appelle le garde-fou des fichiers. Rien n'oblige ces trois chemins à rester identiques.

## Acceptance Criteria

1. **`cassini plan` montre les fichiers voisins**
   **Given** un dossier de projet avec des fichiers de données non ouverts
   **When** `cassini plan` compose une phrase avec ce projet désigné
   **Then** la vue montrée au modèle porte les mêmes `unloaded_files` que `plan.propose` sur le même projet et la même phrase : mêmes fichiers, même ordre, mêmes chemins relatifs, même borne
2. **`cassini plan` applique le garde-fou des fichiers**
   **Given** un plan du modèle qui ouvre un fichier ni montré ni écrit dans la demande
   **When** `cassini plan` le rend
   **Then** il affiche la question du garde-fou avec `"source": "guard"`, code 0, comme `plan.propose`
3. **Les mesures composent comme le panneau**
   **Given** une barre de `ai/tests` dont l'inventaire déclare des fichiers non ouverts
   **When** elle compose et note une phrase
   **Then** ces fichiers passent par le même filtre, le même ordre et la même borne que dans `plan.propose`, et le plan noté est passé par le garde-fou des fichiers
4. **Les trois chemins ne peuvent plus diverger sans qu'un test échoue**
   **Given** un même inventaire, une même liste de fichiers et une même phrase
   **When** la vue et le garde-fou sont appliqués par `plan.propose`, par `cassini plan` et par le banc de mesure
   **Then** un test sans modèle vérifie que les trois rendent la même vue et le même plan gardé
5. **Les tests couvrent la condition trouvée et corrigée**
   **Given** les suites de `cassini-core`, `cassini` et `cassini-ai`
   **When** elles tournent
   **Then** un test qui échoue sur le défaut et passe avec la correction couvre chacun des critères 1 à 3, et les barres sans modèle de `ai/tests` restent vertes
6. **Ou : aucun changement n'est nécessaire, avec la preuve**
   **Given** la reproduction
   **When** elle est jouée sur le code actuel
   **Then** `cassini plan` et les mesures montrent déjà les fichiers et appliquent déjà le garde-fou, avec la preuve dans Notes. Ceci remplace les critères 1 à 5

## Boundaries

- Le modèle, son entraînement, ses phrases d'entraînement et le prompt ne changent pas.
- `plan.propose`, l'extension, `project.inventory`, le journal et le rejeu ne changent pas.
- Les réponses attendues des barres ne changent pas, sauf pour une phrase dont l'attendu supposait l'absence des fichiers. Chaque changement de ce genre est nommé dans le plan.
- Aucun réseau. Lecture seule et bornée des fichiers voisins, comme au bug 11.

## References

- parent — none
- bug d'origine — _bmad-output/backlog/bug-le-modele-ne-voit-jamais-les-fichiers-poses-a-cote-du-projet.md
- son plan, « Hors champ » — _bmad-output/backlog/bug-le-modele-ne-voit-jamais-les-fichiers-poses-a-cote-du-projet-plan.md
- contrat d'architecture — _bmad-output/initiative-cassini-mvp/architecture-noyau-et-facade-qgis/architecture-noyau-et-facade-qgis.md, AD-9 et AD-23
- mesures du modèle — docs/couverture-phrases-reelles.md
- Note: chemins utiles — mesures du vrai modèle dans `ai/tests/*_reel.rs`, sonde `qgis-plugin/tests/probe_unloaded_files.py`.

## Notes

- Decision: 2026-12-04 — le propriétaire place ce bug juste après le bug 17, avant les prochaines comparaisons de modèles.
- Decision: 2026-12-04 — `cassini plan` désigne le projet par une option `--project <fichier.qgz>`, comme `cassini run` et `cassini mcp`. Les fichiers voisins se lisent dans le dossier de ce fichier. Sans l'option, la commande garde son comportement actuel.
- Decision: 2026-12-04 — dans les barres de `ai/tests`, les fichiers non ouverts viennent de la clé `unloaded_files` de l'inventaire de la barre, sans lecture de disque, et passent par le même filtre, le même ordre et la même borne que dans `plan.propose`.
- Decision: 2026-12-04 — la redemande élargie (ticket 5.48) et la complétion des conversions de points (11.22, déjà reportée dans deferred-work), sur lesquelles `cassini plan` diffère aussi de `plan.propose`, restent hors de ce ticket.

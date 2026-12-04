---
id: 25
type: story
title: "Le modèle apprend à ouvrir un fichier listé à côté du projet, désigné par un mot de son nom, GeoTIFF compris"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: medium
---

# Le modèle apprend à ouvrir un fichier listé à côté du projet, désigné par un mot de son nom, GeoTIFF compris

## Description

Depuis le bug 11, le modèle voit les fichiers de données posés à côté du projet (`unloaded_files`) ; depuis le bug 19, un exemple qui ouvre un GeoTIFF listé est accepté. La famille d'entraînement `ouverture` n'enseigne pourtant que des vecteurs, désignés par leur chemin ou leur thème. Un utilisateur dit plutôt « ouvre le MNT nord » ou « ajoute les cantons » pour `donnees/mnt_nord.tif` ou `limites/cantons.geojson`. Il faut une famille d'exemples qui apprenne à choisir, parmi les fichiers listés, celui que la demande désigne, pour le réentraînement 0.5.0.

## Acceptance Criteria

1. **Un fichier désigné par un mot de son nom s'ouvre**
   **Given** un inventaire dont `unloaded_files` liste 2 à 5 fichiers, vecteurs et rasters, dans des sous-dossiers
   **When** la demande désigne l'un d'eux par un mot ou une partie de son nom, sans chemin ni extension
   **Then** l'attendu est un seul `layer.add` sur ce chemin exact : `path` pour un vecteur, `raster` pour un GeoTIFF
2. **Deux fichiers désignés s'ouvrent tous deux**
   **Given** le même genre d'inventaire
   **When** la demande en désigne deux
   **Then** l'attendu est deux `layer.add`, dans l'ordre de la demande
3. **Une désignation ambiguë ou absente pose une question**
   **Given** deux fichiers listés qui répondent au même mot, ou aucun qui y réponde
   **When** la demande est posée
   **Then** l'attendu est une question qui nomme les fichiers en cause (ambiguïté) ou dit qu'aucun fichier listé ne correspond, jamais un chemin inventé
4. **Le jeu reste reproductible et vérifié**
   **Given** la régénération du jeu (graine 1)
   **When** elle tourne deux fois
   **Then** les fichiers sont identiques, la nouvelle famille n'est pas vide, chaque exemple passe la vérification d'un exemple (`validate`), et le jeu reste sous la borne de jetons de l'entraînement
5. **Les tests couvrent la famille**
   **Given** les suites de `cassini-training`
   **When** elles tournent
   **Then** des tests vérifient les critères 1 à 3 sur des exemples engendrés

## Boundaries

- Rien ne change dans le noyau, l'extension, le prompt ni le modèle installé : l'effet vient au réentraînement 0.5.0.
- La famille `ouverture` existante n'est pas modifiée ; le flux des autres familles n'est pas modifié au-delà de l'ajout d'une famille (le nombre total d'exemples peut monter).

## References

- parent — none
- bugs d'origine — _bmad-output/backlog/bug-le-modele-ne-voit-jamais-les-fichiers-poses-a-cote-du-projet.md (bug 11), _bmad-output/backlog/bug-la-chaine-d-entrainement-contredit-le-catalogue-sur-les-rasters-listes-et-la-duree-d-un-trajet.md (bug 19)
- code — training/src/families/project_data.rs (`ouverture`, `other_file`), training/src/inventories.rs (`File`, `Builder::add_file`, `finish`), training/src/families/mod.rs (liste des familles), training/src/lib.rs (`validate`)
- doc — docs/entrainement-du-modele.md (tableau des familles)

## Notes

- Decision: 2026-12-04 — point 13 de la liste du propriétaire, dernier avant le réentraînement civil 0.5.0, à régler sans le consulter.

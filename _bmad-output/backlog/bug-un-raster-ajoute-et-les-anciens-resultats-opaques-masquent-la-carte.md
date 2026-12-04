---
id: 23
type: bug
title: "Un raster ajouté se pose au-dessus de tout, et les résultats opaques d'un ancien projet masquent la carte du PDF"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: high
severity: P2
---

# Un raster ajouté se pose au-dessus de tout, et les résultats opaques d'un ancien projet masquent la carte du PDF

## Description

Deux défauts d'ordre et de rendu restent après les bogues 3 et 7. Un GeoTIFF ouvert par `layer.add` (`raster`) entre en tête de l'arbre du projet et cache toutes les couches vecteur sur la carte et le PDF qui suivent. Dans un projet antérieur à ces bogues, les sorties de polygones de Cassini déjà présentes gardent leur remplissage plein en tête de l'arbre : sur le PDF, elles cachent l'image, les routes et les points. Il faut qu'un raster ajouté se range avec les rasters, sous les vecteurs, et que le PDF d'un ancien projet laisse voir la carte, sans toucher au projet.

## Reproduction

1. Projet avec une image ou un MNT et des couches de routes et de points. `layer.add {raster: "donnees/mnt.tif"}` : la couche entre en tête (`QgisBackend.add`, `qgis-plugin/cassini_qgis/layer_add.py`, `_open_raster`) ; le PDF suivant ne montre que le MNT. Relevé au deferred-work (bogue 3 du backlog, 2026-12-03).
2. Projet d'avant le bogue 7 : sorties `100-…`, `101-…`, `102-…` (polygones, symbole par défaut plein) en tête de l'arbre. `layout.export_pdf` : la carte n'est qu'un aplat ; la sonde `probe_pdf_charge.py` le note (« les sorties 100-102 d'un projet d'avant restent en tête et opaques »). Même constat sur une carte de recette du 2026-12-02 (décompte par zone rose plein au-dessus de tout).

## Cause Hypothesis

`_open_raster` appelle `backend.add`, qui pose en tête ; la règle du bogue 3 ne vise que les polygones. Le bogue 7 a décidé de ne jamais déplacer une couche déjà au projet ; rien ne traite donc les sorties d'avant, et l'export dessine l'arbre tel quel.

## Acceptance Criteria

1. **Un raster ajouté se range avec les rasters**
   **Given** un projet avec des vecteurs et au moins un raster dessiné
   **When** `layer.add` ouvre un GeoTIFF
   **Then** il se pose juste au-dessus du premier raster dessiné de l'arbre, dans son groupe ; sans raster dessiné, en bas de la racine ; son rendu et le résultat du geste ne changent pas
2. **Le PDF d'un ancien projet laisse voir la carte**
   **Given** une sortie de polygones de Cassini (nom de sortie `N-famille.verbe…`) au symbole simple plein, posée au-dessus de points ou de lignes
   **When** `layout.export_pdf` dessine la carte
   **Then** sur la page, elle est dessinée éclaircie (règle du bogue 3) et sous les points et les lignes ; la couche du projet garde son rang et son style
3. **Le reste du PDF ne change pas**
   **Given** une couche qui n'est pas une sortie de Cassini, une sortie déjà éclaircie ou stylée, ou un résultat du plan mis en évidence (`focus`)
   **When** le PDF est exporté
   **Then** son rendu et son rang sur la page sont ceux d'avant
4. **Les tests couvrent la condition trouvée et corrigée**
   **Given** les tests sans QGIS de l'extension et la sonde du projet chargé
   **When** ils tournent
   **Then** un test qui échoue sur le défaut et passe avec la correction couvre les critères 1 et 2, et le PNG du PDF de la sonde est regardé (règle de CLAUDE.md)
5. **Ou : aucun changement n'est nécessaire, avec la preuve**
   **Given** la reproduction
   **When** elle est jouée sur le code actuel
   **Then** le raster se range déjà et le PDF laisse déjà voir la carte, avec la preuve dans Notes. Ceci remplace les critères 1 à 4

## Boundaries

- Le noyau, le catalogue et les résultats des gestes ne changent pas (AD-11 : un journal d'avant se rejoue à l'identique).
- Aucune couche du projet n'est déplacée ni restylée par l'export ; seules des copies de la mise en page le sont, comme les clones des bogues 7.9 et 10.

## References

- parent — none
- règle des surfaces — _bmad-output/backlog/bug-une-couche-ajoutee-se-pose-au-dessus-de-tout-et-masque-la-carte-plan.md (bogue 3)
- sorties d'analyse — _bmad-output/backlog/bug-un-resultat-d-analyse-precedent-masque-la-carte-du-pdf-plan.md (bogue 7)
- code — qgis-plugin/cassini_qgis/layer_add.py (`surface_slot`, `soften`, `_open_raster`), qgis-plugin/cassini_qgis/layout_export.py (`OUTPUT_NAME`, clones de la carte vers la l. 1034)
- sonde — qgis-plugin/tests/probe_pdf_charge.py

## Notes

- Decision: 2026-12-04 — point 11 de la liste du propriétaire, à régler sans le consulter. Le raster ajouté se range au-dessus du premier raster dessiné (un MNT s'ouvre pour être vu en fond, sous les vecteurs, au-dessus des fonds plus anciens), rendu opaque inchangé. Les sorties opaques d'un ancien projet ne sont corrigées que sur la page du PDF, par une copie : la décision du bogue 7 (une couche déjà au projet n'est jamais déplacée) tient pour le projet.

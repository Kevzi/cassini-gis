---
id: 24
type: bug
title: "La légende d'une page d'atlas perd une couche repliée dont la classe gardée est absente de la page, et n'y montre jamais une image en couleurs"
parent: none
covers: []
after: []
assignee: ""
refined: true
hitl: false
risk: high
severity: P3
---

# La légende d'une page d'atlas perd une couche repliée dont la classe gardée est absente de la page, et n'y montre jamais une image en couleurs

## Description

Quand la légende d'un atlas ne tient pas, elle est repliée : chaque couche garde un seul symbole, choisi sur l'emprise de départ. QGIS filtre ensuite la légende sur chaque page. Une couche dont le symbole gardé n'est pas sur la page sort de la légende, même si d'autres de ses classes y sont dessinées ; une image en couleurs (RVB), repliée sur son seul nom et sans symbole, n'y figure jamais. Il faut que chaque page d'atlas cite les couches qu'elle dessine, image en couleurs comprise.

## Reproduction

1. Atlas (`layout.export_atlas`) d'un projet dont la légende est repliée (assez de couches pour que `fit_legend` replie), avec une couche catégorisée dont la classe gardée n'existe que sur la première page, et une image RVB.
2. Pages suivantes : la couche catégorisée manque à la légende alors que d'autres de ses classes sont dessinées ; l'image RVB manque sur toutes les pages.
3. Relevé par la relecture du bogue 10 du backlog (deferred-work, 2026-12-03) et par une recette du 2026-12-02 (légende d'atlas).

## Cause Hypothesis

`collapse_legend` (`qgis-plugin/cassini_qgis/layout_export.py`) pose un ordre de nœuds à un seul symbole par couche, et aucun pour une image RVB ; `mount_atlas` remet le filtre de la légende sur la carte, qui ôte une couche sans nœud dessiné sur la page.

## Acceptance Criteria

1. **Une couche dessinée sur la page reste à la légende**
   **Given** un atlas à légende repliée et une couche dont certaines classes sont sur la page et pas la classe gardée au repli
   **When** la page est exportée
   **Then** la couche figure à la légende de la page, par les classes que la page dessine
2. **Une image en couleurs figure à la légende de ses pages**
   **Given** un atlas dont une page dessine une image RVB
   **When** la page est exportée
   **Then** l'image figure à la légende, sans le carré rouge trompeur du bogue 10 (canaux nommés « Rouge », « Vert », « Bleu », ou son nom)
3. **L'export simple ne change pas**
   **Given** un export PDF sans atlas
   **When** la légende est repliée
   **Then** elle est la même qu'avant
4. **Les tests couvrent la condition trouvée et corrigée**
   **Given** les tests sans QGIS de l'extension et la sonde d'atlas sous QGIS 3.44
   **When** ils tournent
   **Then** les critères 1 et 2 sont vérifiés sur les pages exportées, PNG regardés (règle de CLAUDE.md)
5. **Ou : aucun changement n'est nécessaire, avec la preuve**
   **Given** la reproduction
   **When** elle est jouée sur le code actuel
   **Then** les pages citent déjà ces couches, avec la preuve dans Notes. Ceci remplace les critères 1 à 4

## Boundaries

- Le noyau, le catalogue et le résultat de l'atlas ne changent pas.
- Aucune couche du projet n'est restylée ; seuls les nœuds de la légende de la mise en page d'atlas le sont.
- La légende ne déborde jamais de sa colonne (garantie de `fit_legend`).

## References

- parent — none
- bogue d'origine — _bmad-output/backlog/bug-la-legende-du-pdf-garde-des-details-illisibles-plan.md (bogue 10)
- code — qgis-plugin/cassini_qgis/layout_export.py (`collapse_legend`, `fit_legend`, `mount_atlas`, `name_color_bands`)
- sondes — qgis-plugin/tests/probe_atlas.py, qgis-plugin/tests/probe_pdf_charge.py

## Notes

- Decision: 2026-12-04 — point 10 de la liste du propriétaire, à régler sans le consulter. Dans un atlas, le repli ne réduit plus une couche à un symbole : il garde tous ses symboles (texte et colonnes réduits restent), et le filtre de chaque page ne garde que ceux qu'elle dessine. Une image RVB garde ses trois canaux nommés « Rouge », « Vert », « Bleu » (`name_color_bands`), que le filtre garde quand l'image est sur la page. L'export simple garde son repli à un symbole.

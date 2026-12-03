---
title: "La légende du PDF n'affiche plus « Band 1 (Gray) » sous les rasters à une bande"
type: 'bugfix'
ticket: '15'
created: '2026-12-03'
status: 'built'
baseline_revision: '4b54c3fe40a0147e5b9d85f398b935df9aee428f'
route: 'oneshot'
route_source: 'auto'
risk: 'low'
review: 'quick'
review_source: 'pinned'
lenses_ran: ['quick']
review_loop_iteration: 0
context: []
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Dans la légende d'un PDF exporté sans `focus` (export hors plan, atlas), chaque raster à une bande (MNT, ombrage, résultats de terrain) porte l'intitulé technique de QGIS « Band 1 (Gray) » au-dessus de sa rampe : `hide_band_label` n'est appliqué que quand `focus.hide_band_labels` est vrai (entrée 6.9/7.9).

**Approach:** Dans `layout_export.py`, `compose` applique `hide_band_label` à chaque couche de la légende, avec ou sans `focus` (le nom de la couche et sa rampe restent ; un premier libellé posé par Cassini reste) ; `focus.hide_band_labels` reste accepté tel quel (schéma du noyau et journaux inchangés). Test unitaire de `hide_band_label` sur doublure de `qgis.core`, contrôle [bogue 15] dans `probe_pdf_charge.py` : aucun texte « Band N ( » dans la légende d'aucun export ni d'aucune page d'atlas.

Decision (2026-12-03, accord préalable du propriétaire pour la 0.1.7) : l'intitulé est ôté par l'extension sans paramètre du noyau. Le noyau a déjà tranché qu'il n'a pas sa place dans une légende de Cassini (`focus.rs` le met toujours à vrai) ; le paramètre ne peut pas s'étendre aux exports sans `focus` sans changer le catalogue figé des commandes ; c'est une mise en forme de la légende du même ordre que `OUTPUT_LABEL`, le repli et l'arrondi des rampes (bogue 10), déjà faits par l'extension. AD-5 et la précision 7.9 restent tels quels : rien n'est choisi par l'extension sur le contenu du plan.

</frozen-after-approval>

## Implementation Notes

Route `oneshot` : une condition ôtée dans `compose`, deux docstrings, un test unitaire, un contrôle de sonde (moins de 100 lignes).

- Reproduction : la sonde du projet chargé ne montrait pas le défaut tel quel : ses légendes sont toutes repliées (26 couches, 180 classes d'occupation), et le repli ôte déjà les simples libellés. Export ajouté, « a3-deplie » (occupations masquées le temps de l'export, essai de `fit_legend` relevé par un espion : `(1.0, 1, False)`). Code d'avant : ÉCHEC [bogue 15] a3-deplie, « Band 1 (Gray) » sous l'ombrage et le MNT, « Band 1 (Red) », « Band 2 (Green) », « Band 3 (Blue) » sous l'orthophoto (PNG regardé).
- `layout_export.py` : `compose` appelle `hide_band_label` pour toute couche, avec ou sans `focus` ; `focus.hide_band_labels` reste lu et vérifié (schéma du noyau inchangé), sans effet propre.
- Decision (2026-12-03, accord préalable du propriétaire pour la 0.1.7) : l'image en couleurs, qui porte aussi « Band N (…) », garde ses trois carrés nommés par leur canal, « Rouge », « Vert », « Bleu » (`color_band_labels`, `name_color_bands`, nœud de légende seul). L'ôter de la légende dépliée n'est pas possible : une couche sans nœud est retirée par le filtre sur la carte (relevé sous 3.44.15) ; garder un seul carré rouge est le défaut du bogue 10.
- Surprise : sous 3.44.15, `layerOriginalLegendNodes` rend les nœuds déjà réordonnés, alors que `setLegendNodeOrder` et `setLegendNodeUserLabel` prennent l'indice d'avant tout ordre. Une fois l'intitulé ôté, `collapse_legend` choisissait l'indice 0 (l'intitulé) : légendes repliées « sans symbole » pour le MNT et l'ombrage (ÉCHEC [bogue 1] et [bogue 10] au premier essai). Corrigé par `legend_node_index`, qui traduit la place dans l'ordre en place en indice d'origine ; défaut latent depuis 7.9 pour un export de plan replié.
- Tests : `BandLabelTest` (doublure de `qgis.core` : intitulé ôté, ordre en place repris, libellé de Cassini, nœud seul et couche vecteur gardés ; canaux d'une image en couleurs ; appel sans condition dans `compose`). `probe_layout_focus.py` : docstring du contrôle 6 (nom de bande ôté sans `focus` aussi).
- Vérification : 1252 tests unitaires verts, garde de l'extension propre ; `probe_pdf_charge.py` `RÉSULTAT : OK` (12 contrôles [bogue 15], 7 exports et 4 pages d'atlas) ; PNG `a3-deplie` regardé (ombrage « 203 / 155 », MNT « 1 326 / -30 » sans intitulé, ortho-2024 « Rouge / Vert / Bleu ») et `a3-paysage` (légende repliée, MNT et ombrage avec leur rampe, ortho-2024 par son nom) ; sondes `probe_layout_export`, `probe_layout_focus`, `probe_legend_loaded`, `probe_grid_readability`, `probe_layout_portrait`, `probe_atlas_framing`, `probe_layer_add_surface`, `probe_layer_names` : `RÉSULTAT : OK`. `.aux.xml` de `fixtures/` supprimés.
- Après relecture : le chemin pris est plus large que la ligne de route du début (noms des canaux d'une image en couleurs, `legend_node_index` dans `collapse_legend`), voir les deux points ci-dessus ; sondes `probe_pdf_charge.py` et `probe_layout_focus.py` relancées : `RÉSULTAT : OK`.

## Review Triage Log

Passe 1 (2026-12-03, lentille `quick`) : high 0, medium 1, low 6, false 0, maybe-false 0 ; 1 rejetée.

| # | Constat | Verdict | Route | Preuve / action |
|---|---------|---------|-------|-----------------|
| 1 | Les noms « Rouge / Vert / Bleu » des canaux d'une image en couleurs dépassent l'intention gelée | medium | gardé, décision consignée | Le critère 1 du ticket demande qu'aucun « Band N (…) » ne reste dans la légende ; l'image RVB en porte trois. On ne peut pas ôter ses nœuds (la couche disparaîtrait sous le filtre sur la carte), et un seul carré rouge, c'est le bogue 10. La décision est consignée plus haut, sur accord préalable du propriétaire ; à confirmer par lui. |
| 2 | `probe_layout_focus` : le contrôle 6 ne vérifiait pas l'absence de l'intitulé sans `focus` | low | patch | Assertion ajoutée et libellé du contrôle corrigé ; sonde OK. |
| 3 | Le test « ordre en place » prenait l'ordre identité | low | patch | L'ordre `[2, 0, 1]` doit donner `[0, 1]`. |
| 4 | `legend_node_index` et `name_color_bands` n'avaient pas de test | low | patch | Tests sur doublure : sans ordre, avec ordre, place hors de l'ordre ; canaux nommés ; ordre posé ou nombre de nœuds inattendu laissés tels quels. |
| 5 | Le test de `compose` lit le code source et se coupe sur les triples guillemets | low | patch | Il cherche maintenant l'absence de `hide_bands` et la présence des deux appels. Un test de comportement de `compose` demanderait une doublure de QGIS entière : la sonde le couvre. |
| 6a | L'expression de la sonde manquait « Band 1: description (Gray) » | low | patch | Expression `^Bande? \d+ ?[(:]`. |
| 6b | `check_legend` n'est pas lancé sur `a3-deplie` | low | rejeté | Ses occupations sont masquées exprès, donc le contrôle « absentes de la légende » échouerait. Les rampes et la légende dépliée sont vérifiées par `check_unfolded`, et le PNG a été regardé. |
| 7 | La visibilité n'était pas remise si `gesture.start` levait une erreur | low | patch | Elle est remise dans `except`, puis l'erreur est relancée. |
| 8 | L'essai de légende relevé pouvait passer d'un montage à l'export suivant | low | patch | `state.pop("legend_step")` avant chaque export. |

## Verification

**Commands:**
- `python3 -m unittest discover -s qgis-plugin/tests` ; `python3 qgis-plugin/tests/check_extension.py` -- vert
- `probe_pdf_charge.py` sous QGIS 3.44.15 (`QT_QPA_PLATFORM=windows`) -- [bogue 15] en ÉCHEC avant, OK après ; `RÉSULTAT : OK`
- sondes PDF existantes (`probe_layout_export`, `probe_layout_focus`, `probe_legend_loaded`, `probe_grid_readability`, `probe_layout_portrait`, `probe_atlas_framing`, `probe_layer_add_surface`, `probe_layer_names`) -- OK

**Manual checks:**
- PNG A3 paysage regardé : MNT, ombrage et résultats raster nommés, rampe gardée, aucun « Band 1 (Gray) ».

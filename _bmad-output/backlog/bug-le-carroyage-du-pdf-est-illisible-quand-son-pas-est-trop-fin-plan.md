---
title: 'Le carroyage du PDF reste lisible quand son pas est fin pour la carte'
type: 'bugfix'
ticket: '2'
created: '2026-12-03'
status: 'built'
baseline_revision: '49c540b8dfdc57c7cca7159b694be6d35e83ec7d'
route: 'full'
route_source: 'auto'
risk: 'medium'
review: 'quick'
review_source: 'pinned'
lenses_ran: ['quick']
review_loop_iteration: 2
context: []
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** `layout.export_pdf` applique le pas du carroyage tel quel : 1 km sur une carte d'environ 60 km trace une soixantaine de lignes noires par côté, chacune étiquetée ; les étiquettes se chevauchent et le maillage masque la carte.

**Approach:** Dans l'extension seule, le pas demandé est gardé (toutes les lignes restent), mais quand l'écart entre deux lignes sur la page est trop petit, seule une ligne sur N porte sa coordonnée (N pris dans 1, 2, 5, 10, 20, 50…, assez grand pour que deux étiquettes ne se touchent pas), et le trait passe en gris fin ; le résultat porte un avertissement qui dit ce qui a été adapté.

Decision (2026-12-03) : garder le pas et n'étiqueter qu'une ligne sur N, plutôt qu'agrandir le pas ou refuser. Agrandir le pas serait une décision de l'extension contre la demande (« Le noyau décide ; ce module exécute », principe 7) et changerait le PDF rejoué ; refuser à 60 lignes casserait un pas que le catalogue admet (jusqu'à 200 lignes par axe, AD-8). Le précédent existe déjà : le carroyage MGRS ôte ses étiquettes au-delà de 60 lignes (`MAX_LABELLED_LINES`).

Decision (2026-12-03) : aucun changement du contrat : `warnings` existe déjà dans le résultat de `layout.export_pdf` (entrée 7.9), le catalogue des commandes reste figé.

Decision (2026-12-03, après la seconde relecture) : le noyau n'est pas touché. Deux essais pour qu'un journal d'avant ce correctif, avec un carroyage serré, se rejoue à l'identique (`warnings` dans `LATE_FIELDS`, puis essai des combinaisons) ont montré des défauts de fond : `warnings` absent veut d'ordinaire dire « aucun avertissement », pas « ligne ancienne », et une ligne qui portait déjà un avertissement de l'entrée 7.9 divergerait quand même. Règle du dépôt (deux essais, puis s'arrêter et expliquer) : retiré, laissé au propriétaire (deferred-work). Conséquence connue : un tel journal d'avant diverge au rejeu (`replay.diverged`) ; un journal écrit après rejoue à l'identique (l'avertissement est déterministe).

Decision (2026-12-03) : le carroyage MGRS garde sa règle d'étiquettes (aucune au-delà de 60 lignes) mais reçoit le même trait allégé et le même avertissement quand ses lignes sont serrées.

## Boundaries & Constraints

**Always:** un pas raisonnable (écart sur la page assez grand) donne exactement la mise en page d'avant (une seule grille, trait par défaut, aucun avertissement) ; les étiquettes restent à gauche (Y) et en bas (X), au format décimal d'avant ; les valeurs étiquetées sont des multiples de N × pas ; accès à Qt par `qgis.PyQt` ; commentaires et docstrings en français.

**Never:** changer le pas demandé, le seuil de 200 lignes, le noyau, le schéma ou le résultat hors `warnings` ; ajouter une dépendance ; passer par une expression calculée pour les étiquettes.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Pas trop fin | UTM 31N, carte ~60 km, `projected` 1 km | toutes les lignes, trait gris fin ; étiquettes tous les 5 km, sans chevauchement ; `warnings` dit « une ligne sur 5 » et le trait allégé | No error expected |
| Pas raisonnable | même carte, 10 km | grille d'avant, aucun avertissement | No error expected |
| Graticule serré | `degrees` 0,01° sur ~0,8° | même règle, étiquettes à N × 0,01° | No error expected |
| MGRS serré | `mgrs` 1 km sur ~60 km | trait allégé, avertissement ; étiquettes selon la règle d'avant | No error expected |
| Plus de 200 lignes | 124 m sur 25 km | refus `layout.bad_params` d'avant | sans fichier |

</frozen-after-approval>

## Code Map

- `qgis-plugin/cassini_qgis/layout_export.py` -- `check_grid_density` (l. 137) et constantes du carroyage (l. 112-120) : y ajouter une fonction pure `grid_readability(frame, interval, map_size, font_points, decimals)` → `(label_step, light, spacing_mm)` et le texte d'avertissement. `compose` (l. 697-752) : grille portée par `grid_map` ; c'est là qu'on allège le trait et qu'on pose, si N > 1, une seconde `QgsLayoutItemMapGrid` à N × pas en `GridStyle.FrameAnnotationsOnly` portant les étiquettes (la première n'en porte plus). `warnings` (l. 679) remonte déjà jusqu'au résultat (l. 1460-1474). Taille de la carte : 200 × 160 mm × (fx, fy) ; police des étiquettes `points(6)`. Docstring du module (§ « Lisibilité ») à compléter.
- `qgis-plugin/tests/test_layout_export.py` -- à côté de `test_grid_density_helper` (l. 590) : tests de `grid_readability`.
- `qgis-plugin/tests/probe_legend_loaded.py` -- modèle de sonde sous QGIS réel (projet en mémoire, espion sur `exportToPdf`, rendu PNG).
- `mount_atlas` (l. 1204) ne passe pas de grille : non touché.
- `core/src/commands/layout_export_pdf.rs` -- `warnings: Vec<String>` déjà au résultat : ne pas toucher.
- `qgis-plugin/README.md` -- essai manuel 6 (carroyage) : dire la règle du pas fin.

## Tasks & Acceptance

**Execution:**
- [x] `qgis-plugin/cassini_qgis/layout_export.py` -- `grid_readability` (écart = pas / côté du cadre × côté de la carte en mm, par axe ; en bas, les X côte à côte : N × écart X ≥ largeur de l'abscisse la plus longue (0,556 em par chiffre) + 1,5 mm ; à gauche, les Y l'une sous l'autre : N × écart Y ≥ hauteur du texte + 1,5 mm ; N = premier de 1, 2, 5, 10… qui satisfait les deux ; trait allégé sous 5 mm d'écart) et `grid_warning(label_step, light, spacing_mm)` ; brancher dans `compose` -- corrige le défaut sans changer un pas raisonnable.
- [x] `qgis-plugin/tests/test_layout_export.py` -- 60 km / 1 km → N = 5 et trait allégé (échoue avant) ; 60 km / 10 km → N = 1, pas allégé ; A3 de 23 km au pas de 1 km (12 mm) → grille d'avant ; graticule ; avertissement vide quand rien n'est adapté.
- [x] `qgis-plugin/tests/probe_grid_readability.py` -- sonde sous QGIS réel : projet UTM 31N ~60 km, export 1 km puis 10 km par le geste ; relève les grilles de la mise en page avant l'export ; écrit PDF et PNG.
- [x] `qgis-plugin/README.md`, docstring du module (§ « Lisibilité ») -- la règle du pas fin.

**Acceptance Criteria:**
- Given la sonde sous QGIS 3.44.15, when elle exporte à 1 km, then la grille étiquetée a un pas de 5 km, le trait est fin, et `warnings` le dit ; when elle exporte à 10 km, then une seule grille, trait par défaut, aucun `warnings`.
- Given le PDF à 1 km rendu en PNG, when on le regarde, then la carte se voit sous la grille et aucune étiquette n'en chevauche une autre.

## Implementation Notes

- Implémenté directement, sans sous-agent de codage : le contexte de cette session (règles du dépôt, catalogue, AD) est déjà chargé et un agent neuf démarrerait hors de ce dépôt.
- `layout_export.py` : `grid_readability` (écart sur la page, largeur d'étiquette estimée d'après le nombre de caractères des valeurs aux bords, N pris dans 1, 2, 5, 10…) et `grid_warning` ; `compose` monte la grille par `add_grid` : la grille au pas demandé (trait 0,1 mm gris (90, 90, 90, 170) sous 5 mm d'écart), sans étiquette si N > 1, plus une grille `FrameAnnotationsOnly` à N × pas qui porte les étiquettes. Le MGRS garde N = 1 et sa règle d'étiquettes.
- Sonde `probe_grid_readability.py`, quatre cas (1 km, 10 km, 0,01°, MGRS 1 km). Sur le code d'avant : ÉCHEC (une grille noire de 0,3 mm, 60 étiquettes qui se chevauchent en bas, aucun avertissement) ; après : OK, 10 km inchangé (une grille, 0,3 mm, aucun avertissement).
- Après relecture 1 : règle par axe (voir Plan Change Log). Essai d'un changement du rejeu (`warnings` dans `LATE_FIELDS`, puis combinaisons) : défauts relevés en relecture 2, retiré (voir Decision) ; le noyau n'est pas touché, aucun contrôle Rust n'est donc dû.
- Sondes finales sous QGIS 3.44.15 : `probe_grid_readability.py` OK (quatre cas) ; `probe_layout_export.py` (Villeneuve, hors dépôt) OK, son A3 au pas de 1 km garde une seule grille étiquetée à chaque kilomètre. PNG regardés : à 1 km sur 60 km, carte lisible sous un quadrillage gris fin, étiquettes tous les 5 km sans chevauchement ; à 10 km et sur l'A3, rendu d'avant.
- Surprise : un geste gardé seulement dans une variable locale est ramassé avant sa réponse ; la sonde les tient dans une liste.

## Plan Change Log

- 2026-12-03, relecture 1 (rapide) : la règle d'étiquettes prenait la largeur de l'ordonnée la plus longue (sept chiffres) pour les deux axes, avec 0,6 em par chiffre et 3 mm de marge ; un A3 au pas de 1 km sur 23 km (12 mm d'écart, cas de `probe_layout_export.py`) passait à une ligne sur 2 avec un avertissement, et cette sonde échouait. Amendé : tâche de `layout_export.py` (règle par axe, 0,556 em, 1,5 mm), test A3 ajouté, sonde `probe_layout_export.py` ajoutée à la vérification. État évité : une grille raisonnable changée. KEEP : la seconde grille `FrameAnnotationsOnly` au pas × N, le trait allégé sous 5 mm, le texte de `grid_warning`, la sonde à quatre cas. Code amendé en place, pas reconstruit de zéro : seule `grid_readability` change.

## Review Triage Log

**Passe 1 (2026-12-03, lentille `quick`)** — high 2, medium 2, low 4, false 0, maybe-false 0 ; un rejeté (édition du plan).

| # | Constat | Verdict | Route | Preuve / action |
|---|---------|---------|-------|-----------------|
| 1 | `probe_layout_export.py` (A3, 1 km sur 23 km) échoue : seconde grille et avertissement | high | bad_plan | Calcul refait : 12,1 mm d'écart < 14,9 mm exigés. Règle par axe (Plan Change Log) ; la sonde repasse OK sous QGIS. |
| 2 | Une grille à écart confortable est éclaircie : largeur de l'ordonnée appliquée aux deux axes | high | bad_plan (même cause que 1) | Même correction ; test A3 ajouté. |
| 3 | Docstring de la sonde : « Trois exports » pour quatre cas ; trois lignes vides | low | patch | Corrigé. |
| 4 | Carré MGRS « 31T DH » faux pour le cadre de la sonde | low | patch | E 480–540 km, N 4 800 km, zone impaire : « 31T DJ ». Corrigé. |
| 5 | Critère 2 (PDF regardé) non consigné | low | patch | PDF rendus par `gdal_translate` et regardés ; consigné aux Implementation Notes. |
| 6 | Docstring : règle posée hors du § « Lisibilité » | low | patch | Déplacée dans « Lisibilité », seconde grille et trait nommés. |
| 7 | `qgis-plugin/README.md` essai 6 muet sur le pas fin | medium | patch | Phrase ajoutée. |
| 8 | Cases des tâches non cochées | — | rejeté | Correction = édition du plan ; cochées quand même. |
| 9 | (relevé en séance) Un journal d'avant, carroyage serré, divergerait au rejeu : `warnings` nouveau | high | intent_gap tranché | Decision du 2026-12-03 : `warnings` dans `LATE_FIELDS`, combinaisons essayées ; test Rust (échouait avec `LATE_FIELDS` seul sur une ligne résumée). |

## Verification

**Commands:**
- `python3 -m unittest discover -s qgis-plugin/tests` -- expected: tout vert
- `python-qgis-ltr.bat qgis-plugin\tests\probe_grid_readability.py` puis `probe_layout_export.py` (QGIS 3.44.15, `QT_QPA_PLATFORM=windows`) -- expected: `RÉSULTAT : OK` pour les deux

**Manual checks (if no CLI):**
- PNG du PDF à 1 km (`gdal_translate --config GDAL_PDF_DPI 60`) : carte visible, étiquettes espacées.

**Passe 2 (2026-12-03, lentille `quick`, après le changement du rejeu)** — high 2, medium 3, low 1, false 0, maybe-false 0.

| # | Constat | Verdict | Route | Preuve / action |
|---|---------|---------|-------|-----------------|
| 1 | Risque `high` relu en `quick` seul (CLAUDE.md §8) | medium | patch | Le changement du rejeu est retiré : risque revenu à `medium`, plus rien de `high` dans le diff. |
| 2 | `warnings` dans `LATE_FIELDS` : absent veut dire « aucun avertissement » (`skip_serializing_if`), un avertissement nouveau au rejeu passerait inaperçu | high | intent_gap | Vérifié (`layout_export_pdf.rs` l. 309-312). Changement retiré ; question laissée au propriétaire (deferred-work). |
| 3 | Ligne d'avant portant déjà un avertissement 7.9 : diverge quand même | high | intent_gap (même cause que 2) | Vérifié ; retiré avec 2. |
| 4 | Test Rust plus faible que son voisin ; « une ligne qui porte `warnings` le compare » non testé | medium | — | Sans objet : test retiré avec le changement. |
| 5 | Résumés sans empreinte : 2^k essais de taille, faux « identique » plus probable | medium | — | Sans objet : retiré. |
| 6 | Doc de `warnings` dans `layout_export_pdf.rs` (entrée 7.9 seule) devenue incomplète | low | defer | Le noyau n'est pas touché (Never) ; noté au deferred-work avec le point 2. |

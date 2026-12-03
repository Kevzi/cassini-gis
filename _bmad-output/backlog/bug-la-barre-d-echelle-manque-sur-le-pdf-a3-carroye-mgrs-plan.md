---
title: "La barre d'échelle d'un PDF A3 carroyé en MGRS : non reproduit, gardé par la sonde"
type: 'bugfix'
ticket: '8'
created: '2026-12-03'
status: 'built'
baseline_revision: 'c3abff565ad2cf2d2408afce7b9b6fd383e8a483'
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

**Problem:** Un export `layout.export_pdf` en A3 paysage avec un carroyage MGRS de 10 km, sur un projet d'environ 60 km et plus de 20 couches, aurait été rendu sans barre d'échelle.

**Approach:** Reproduire d'abord sous QGIS 3.44.15 réel, sur le projet chargé de `probe_pdf_charge.py` (UTM 31N, 60 × 60 km, 28 couches). Si le défaut ne se reproduit pas, fermer par le critère 3 (aucun changement nécessaire, avec preuve) et garder le cas dans la sonde : un export MGRS 10 km A3 paysage et, pour chaque export simple, un contrôle de la barre (posée, entière sur la page, graduations chiffrées et distinctes, sans chevaucher la carte, la légende, les textes ni la bande des étiquettes du carroyage).

Decision (2026-12-03) : non reproduit (voir les notes) ; aucun changement de l'extension, critère 3 du ticket. La sonde garde le cas pour qu'une régression se voie.

</frozen-after-approval>

## Implementation Notes

Route `oneshot` : aucun code de l'extension, un cas et un contrôle ajoutés à la sonde.

- Reproduction sous QGIS 3.44.15, `QT_QPA_PLATFORM=windows`, sur le code de `c3abff5` : `mgrs-10-km-a3` (`grid` `{"kind": "mgrs", "interval": 10 km, "epsg": 32631, "squares": ["31T DJ", "31T EJ"]}`, comme le noyau le remplit). Barre posée à (14,1 ; 261,6) mm, 113 × 17 mm, sous la carte (bas à 257,4 mm) et sous la bande des étiquettes du carroyage (3,8 mm) ; graduations « 0 7,5 15 km ». PNG regardé : barre chiffrée à gauche sous la carte, encart des carrés au coin bas droit de la carte, étiquettes 70…50 du carroyage au-dessus de la barre sans la toucher.
- `probe_pdf_charge.py` : `check_scalebar` (bogue 8) sur les six exports simples ; bande des étiquettes relevée sur chaque grille (`annotationFrameDistance` + taille du texte). Tous OK.
- Le contrôle a des dents : barre déplacée à titre d'essai à y = 181 mm (gabarit paysage, remis aussitôt) → ÉCHEC [bogue 8] sur les cinq exports paysage (« chevauche carte », « dans la bande des étiquettes du carroyage ») ; le portrait reste OK.
- Cause probable du constat d'origine, non établie : la ligne des sources qui sort de la page (bogue 9) ou un rendu d'avant le bogue 5 ; rien dans le code actuel ne retire la barre quand une grille MGRS est posée (`compose` la pose toujours, `items` la cite).

- Après relecture : bande des étiquettes prise à la hauteur des chiffres (trois quarts du corps), tolérance ramenée à 0,2 mm, contrôle limité à une barre posée sous la carte ; sonde relancée, sept contrôles [bogue 8] OK.

## Review Triage Log

**Passe 1 (2026-12-03, lentille `quick`)** — high 0, medium 0, low 6, false 0, maybe-false 0 ; deux rejetés.

| # | Constat | Verdict | Route | Preuve / action |
|---|---------|---------|-------|-----------------|
| 1 | Tolérance de 0,5 mm plus grande que l'écart à garder ; en A4 la barre ne passait que par la tolérance | low | patch | Bande = écart au cadre + 0,75 × corps (hauteur des chiffres) : A4 184,6 mm < 185, A3 260,5 < 261,6 mm ; tolérance 0,2 mm. Le PNG montre les étiquettes au-dessus de la barre sans contact. |
| 2 | La bande est comparée en hauteur seulement | low | patch | Contrôle limité à une barre sous la carte et qui la recouvre en largeur. |
| 3 | Graduations comparées en texte, pas en place | low | rejeté | Même contrôle que le bogue 4 ; la barre chiffrée a été regardée sur le PNG. |
| 4 | Zone et carrés écrits dans la sonde, pas remplis par le noyau | low | patch (commentaire) | Le noyau ne se construit pas sur ce poste (Rust) ; l'encart, quelle que soit la liste, est calé dans le coin de la carte, jamais sous elle : il ne peut pas prendre la place de la barre. Commentaire corrigé. |
| 5 | Encart et étiquettes du carroyage non contrôlés entre eux | low | rejeté | L'encart est à l'intérieur du cadre, les étiquettes au-dehors ; vu sur le PNG. |
| 6 | Ordre de la liste des contrôles dans la docstring | low | patch | Liste remise dans l'ordre 1 à 8. |

## Verification

**Commands:**
- `python-qgis-ltr.bat qgis-plugin\tests\probe_pdf_charge.py` (QGIS 3.44.15, `QT_QPA_PLATFORM=windows`) -- expected: `RÉSULTAT : OK`, sept contrôles [bogue 8] OK

**Manual checks (if no CLI):**
- PNG `mgrs-10-km-a3.png` (60 dpi) : barre d'échelle chiffrée sous la carte, encart MGRS présent.

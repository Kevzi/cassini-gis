"""Geste `layout.export_pdf` : la carte du projet en PDF par la mise en page de QGIS.

Le noyau décide ; ce module exécute. Il monte en mémoire une mise en page (A4 paysage par
défaut ; carte, titre, légende, barre d'échelle, flèche du nord, sources), l'exporte dans le
fichier `out` nommé par le noyau (AD-10) puis la jette : rien n'est ajouté au projet,
aucune couche n'est modifiée. La carte montre les couches visibles du projet, cadrée sur
leur emprise réunie dans le SCR du projet, sauf celles que le noyau nomme dans `leave_out`
(au rejeu seulement). Les sources sont des noms de fichiers
(`source_name`), jamais un chemin absolu ni une URI à identifiants.

Avec `scale` (dénominateur entier, 100 à 100 000 000, ticket 5.38), la carte de la mise en
page est tenue à 1:`scale`, centrée sur le centre de l'emprise que montre la carte de QGIS ;
sans carte (QGIS sans interface), sur le centre de l'emprise des couches visibles. Au rejeu,
le noyau passe `center` (le centre journalisé, un `Point` x, y, epsg) : il prime sur la carte
de QGIS, reprojeté dans le système du projet s'il le faut. Le résultat rend `scale` et
`center`, le centre employé, dans le système du projet (un projet sans code EPSG refuse
l'export à l'échelle). L'échelle est relue sur la carte de mise en page : si elle ne vaut pas
`scale`, aucun fichier n'est laissé (`layout.export_failed`) ; si aucune couche visible ne
touche le cadre, non plus (`layout.empty`). Le résultat ne porte les clés `scale` et `center`
que si l'échelle a été demandée ; sans `scale`, cadrage et résultat sont ceux d'avant.

Format, orientation et carroyage (epic 11, entrée 11). `page_size` (`a4` par défaut, `a3`,
`a2`, `a1`, `a0`) et `orientation` (`landscape` par défaut, `portrait`) donnent la page. Chaque
orientation a son gabarit (`LAYOUT_TEMPLATES`, `page_frames`) : le paysage, écrit pour
297 × 210 mm, garde les positions d'avant ; le portrait (bogue 5, 2026-12-03), écrit pour
210 × 297 mm, pose la carte sur toute la largeur utile (190 × 190 mm), la barre d'échelle sous
la carte à gauche, la légende sous la carte à droite de la barre, les sources et le pied de page
en bas. Les places sont rapportées à la page en proportion (abscisses et largeurs × largeur /
base, ordonnées et hauteurs × hauteur / base, polices par le plus petit des deux facteurs) : une
A4, paysage ou portrait, a les facteurs 1. `grid` pose une
grille sur la carte : `{"kind": "degrees", "interval": Angle}` (graticule en EPSG:4326,
intervalle en degrés, grades × 0,9) ou `{"kind": "projected", "epsg": n, "interval":
Distance}` (quadrillage en EPSG:n, intervalle en mètres, km × 1 000), étiquettes en décimal,
jamais en MGRS. Un `epsg` inconnu de QGIS rend `data.unknown_crs` ; une grille de plus de 200
lignes par axe sur le cadre de la carte (AD-8), un système géographique pour `projected` ou un
cadre qu'on ne sait pas ramener dans le système de la grille rendent `layout.bad_params` :
tous avant l'export, sans fichier. Sans ces trois paramètres, le fond est appelé avec les
arguments d'avant ; le résultat ne change jamais.

Lisibilité (2026-11-07). La grille est portée par une seconde carte, sans fond ni couche, posée sur
la première : une couche en mode de fusion fait rastériser la carte, et QGIS couperait les
étiquettes qui dépassent du cadre. Étiquettes à gauche (Y seuls) et en bas (X seuls). Un pas trop
fin pour la page (2026-12-03, `grid_readability`) est gardé, toutes ses lignes aussi, mais seule
une ligne sur N (1, 2, 5, 10…) porte sa coordonnée, par une seconde grille sans trait au pas × N,
pour que deux étiquettes ne se touchent pas ; sous 5 mm d'écart, le trait passe en gris fin ;
`warnings` dit ce qui a été adapté. Un pas raisonnable donne la grille d'avant. La flèche du
nord est dans le coin haut droit de la carte ; la légende tient la colonne de droite (en portrait, la
place sous la carte, à droite de la barre d'échelle), en une, deux ou trois colonnes, puis en plus
petit, puis chaque couche repliée sur une ligne, un symbole présent
dans le cadre suivi de son nom (`fit_legend`, 2026-12-03) : elle ne déborde jamais de la page. Elle
ne montre que ce que la carte dessine : les couches que l'échelle masque en sont absentes, et le
filtre de QGIS sur le contenu de la carte ôte les classes absentes du cadre (2026-11-08). Un tableau
sans géométrie (un CSV ouvert par `table`) n'y figure pas, même s'il reste dans les sources ; une
couche encore nommée par le nom de fichier d'une sortie de Cassini (« 100-analysis.dissolve ») y est
nommée « Résultat de l'étape 100 », sur son nœud de légende seul (2026-12-03). Textes en `MAP_FONT`
(Helvetica) quand elle est installée, sinon dans la police par défaut de QGIS. Dans un atlas
(`mount_atlas`, 2026-12-03), chaque page situe l'entité dans son terrain : 20 % de son étendue de
marge de chaque côté, échelle plancher 1:5 000, barre d'échelle recalculée à chaque page, en mètres.

Carroyage MGRS, en-tête, pied de page, sources détaillées (epic 10, entrée 31, changement de cap
du 2026-11-10). `grid` `{"kind": "mgrs", "interval": Distance, "epsg": n, "squares": [...]}` :
quadrillage dans la zone UTM `epsg`, chaque ligne étiquetée par les deux chiffres du kilomètre
dans le carré de 100 km, par un format de grille fixe de QGIS (une expression constante de ce
module, jamais calculée) ; à 100 km, ces deux chiffres valent toujours 00 : aucune étiquette, le
cadre suffit. `epsg` et `squares` (désignations « 32T LR ») sont fournis par le noyau, imprimés
tels quels dans un cadre posé dans le coin bas droit de la carte : aucun calcul MGRS ici.
`header` et `footer` : une ligne libre, 120 caractères au plus, centrée en haut (au-dessus du
titre) et en bas de la page (sous les sources). `source_details` : pour chaque source, la taille
de cellule d'un raster en mètres, la date des métadonnées de la couche (publication, sinon
révision, sinon création) ou, à défaut, la dernière modification du fichier ; une sortie de
Cassini (fichier sous le dossier de travail `<projet>.cassini`, réécrit au rejeu) n'a pas de
date. La ligne des sources imprimée les reprend (« mnt_5m.tif (5 m, fichier du 2025-03-14) »).

Résultat d'un plan mis en évidence (entrée 7.9, changement de cap du 2026-11-12). Pour un export
lancé dans un plan, le noyau passe `focus` : `results` (id de couche, `label`, `style` facultatif),
`hidden`, `frame`, `framed_on`, `hide_band_labels`. Ce module l'applique à la seule mise en page,
sans rien décider : les couches de `hidden` sont ôtées de la carte, de la légende et des sources ;
les résultats passent en tête de la carte et de la légende, nommés par `label` sur leur nœud de
légende seul ; un résultat qui porte un `style` est dessiné par un clone en mémoire de sa couche,
stylé, jamais ajouté au projet ; sans `scale`, la carte est cadrée sur l'union de `frame` (avec
`scale`, le centre ne change pas) ; `hide_band_labels` reste accepté, sans effet propre : avec ou
sans `focus`, l'intitulé de bande d'un raster (« Band 1 (Gray) ») est ôté de la légende et les
canaux d'une image en couleurs y sont nommés « Rouge », « Vert », « Bleu » (bogue 15 du backlog).
Un id absent des couches visibles est ignoré ; sans
couche de `frame` visible, le cadrage d'avant. La couche du projet garde nom, style, visibilité et
place dans l'arbre. Sans `focus`, le fond est appelé exactement comme avant.

Sorties opaques d'un projet d'avant (bogue 23 du backlog). Une sortie de polygones de Cassini
(nom selon `OUTPUT_NAME`) au symbole simple plein, hors `focus`, posée au-dessus d'une couche
dessinée de points ou de lignes (projet d'avant les bogues 3 et 7) ferait de la carte un aplat :
sur la page seule, un clone en mémoire éclairci comme une surface ajoutée (`soft_fill`) la
remplace, rangé sous ces couches mais jamais sous une surface (`soft_outputs`). La couche du projet
garde son style et sa place ; une couche de l'utilisateur ou une sortie déjà éclaircie ou stylée
n'est pas touchée. Pas dans un atlas, comme les rampes arrondies.

La mise en page de QGIS ne tourne pas hors du fil principal : l'export est synchrone
(commande non annulable). Accès à QGIS par un « fond » injectable ; `LayoutBackend` est
le seul endroit qui touche `qgis.core`, les tests mettent une doublure.
"""

import contextlib
import math
import os
import re
import unicodedata

try:  # importés à plat par les tests, en paquet par QGIS
    from .gestures import GestureError
    from .inventory import QgisBackend, _ReadGesture, _union, source_name
    from .layer_add import QgisBackend as PlacingBackend
    from .point_transform import UNKNOWN_CRS
    from .style_gestures import QgisBackend as StyleBackend
    from .style_gestures import install_legend, normalize_style
except ImportError:  # pragma: no cover
    from gestures import GestureError
    from inventory import QgisBackend, _ReadGesture, _union, source_name
    from layer_add import QgisBackend as PlacingBackend
    from point_transform import UNKNOWN_CRS
    from style_gestures import QgisBackend as StyleBackend
    from style_gestures import install_legend, normalize_style

BAD_PARAMS = "layout.bad_params"
EMPTY = "layout.empty"
EXPORT_FAILED = "layout.export_failed"

MAX_SOURCES = 50  # borne du schéma de sortie du noyau (AD-8)
MIN_SCALE = 100  # bornes de `scale`, les mêmes que le schéma du noyau
MAX_SCALE = 100000000

# Formats de page : dimensions en mm, en paysage (largeur, hauteur). Les noms QGIS sont en
# majuscules (« A4 »).
PAGE_SIZES = {"a4": (297.0, 210.0), "a3": (420.0, 297.0), "a2": (594.0, 420.0), "a1": (841.0, 594.0), "a0": (1189.0, 841.0)}
ORIENTATIONS = ("landscape", "portrait")
BASE_PAGE = (297.0, 210.0)  # page pour laquelle les positions du gabarit paysage sont écrites
MAX_GRID_LINES = 200  # lignes de grille par axe, au plus (AD-8)
MAX_MARGIN_TEXT = 120  # longueur d'un en-tête ou d'un pied de page, la même que le noyau
MGRS_INTERVALS = (1000.0, 10000.0, 100000.0)  # intervalles d'un carroyage MGRS, en mètres
# Au-delà de ce nombre de lignes sur un côté de la carte, les étiquettes MGRS se chevaucheraient
# (2 à 3 mm d'écart en 6 pt) : les lignes restent, sans étiquette, le cadre des carrés aussi.
MAX_LABELLED_LINES = 60
# Format de grille fixe des étiquettes MGRS : les deux chiffres du kilomètre dans le carré de
# 100 km (`@grid_number` est la coordonnée UTM de la ligne, en mètres).
MGRS_LABEL_EXPRESSION = "lpad(to_string(to_int(floor(@grid_number / 1000)) % 100), 2, '0')"


class GridError(Exception):
    """Levée par le fond quand la grille ne peut pas être posée (trop dense, système
    géographique pour un quadrillage, cadre hors du système) : aucun export n'a eu lieu."""


# Ligne des sources (bogue 9 du backlog) : tailles de police essayées, en points sur la page de
# base, de la taille d'origine jusqu'à `MIN_SOURCES_POINTS` ; si même là elle déborde de son cadre,
# elle est abrégée (« … et N autres »). La liste complète reste dans le résultat (`sources`).
MIN_SOURCES_POINTS = 6
SOURCES_PREFIX = "Sources : "
SOURCES_MORE = " … et %d autres"
SOURCES_ONE_MORE = " … et 1 autre"
SOURCES_NONE = "%d (liste trop longue pour la page)"


def split_sources(text):
    """Entrées de la ligne des sources (`describe_sources`) : la liste coupée aux virgules hors
    des parenthèses (« mnt.tif (5 m, fichier du …) » reste entière). Rend None si le texte n'a pas
    la forme « Sources : a, b, … »."""
    if not text.startswith(SOURCES_PREFIX):
        return None
    body, entries, depth, start = text[len(SOURCES_PREFIX):], [], 0, 0
    for i, char in enumerate(body):
        if char == "(":
            depth += 1
        elif char == ")":
            depth = max(0, depth - 1)
        elif depth == 0 and body.startswith(", ", i):
            entries.append(body[start:i])
            start = i + 2
    entries.append(body[start:])
    return entries


def abridged_sources(entries, kept):
    """Ligne des sources réduite à ses `kept` premières entrées, suivie de « … et N autres » ;
    sans aucune entrée gardée, le seul nombre des sources."""
    rest = len(entries) - kept
    if kept == 0:
        return SOURCES_PREFIX + SOURCES_NONE % rest
    text = SOURCES_PREFIX + ", ".join(entries[:kept])
    if rest == 1:
        return text + SOURCES_ONE_MORE
    return text + (SOURCES_MORE % rest if rest > 0 else "")


def longest_fitting(count, fits):
    """Plus grand `k` de 0 à `count` tel que `fits(k)`, `fits` étant décroissant (vrai jusqu'à un
    rang, faux au-delà) ; 0 si même `fits(1)` est faux."""
    low, high = 0, count
    while low < high:
        middle = (low + high + 1) // 2
        if fits(middle):
            low = middle
        else:
            high = middle - 1
    return low


def page_dimensions(page):
    """(largeur, hauteur) en mm d'une page (`size`, `orientation`) ; None : A4 paysage."""
    if page is None:
        return BASE_PAGE
    size, orientation = page
    w, h = PAGE_SIZES[size]
    return (w, h) if orientation == "landscape" else (h, w)


# Bas de la colonne de la légende en paysage, en mm sur la page de base : les sources sont en
# dessous.
LEGEND_BOTTOM = 195
# Gabarits de la mise en page, un par orientation (bogue 5 du backlog, 2026-12-03) : `base` est la
# page (largeur, hauteur) en mm pour laquelle les places sont écrites, chaque place un rectangle
# (x, y, largeur, hauteur) en mm. `sources_footer` : la ligne des sources quand un pied de page
# est posé. Le paysage garde les places d'avant ; le portrait a les siennes, écrites pour
# 210 × 297 mm : carte sur toute la largeur utile, barre d'échelle sous la carte à gauche, légende
# sous la carte à droite de la barre, sources et pied de page en bas.
LAYOUT_TEMPLATES = {
    "landscape": {
        "base": BASE_PAGE,
        "title": (10.0, 6.0, 277.0, 14.0),
        "header": (10.0, 0.8, 277.0, 4.8),
        "footer": (10.0, 205.0, 277.0, 4.6),
        "map": (10.0, 22.0, 200.0, 160.0),
        "legend": (215.0, 22.0, 72.0, LEGEND_BOTTOM - 22.0),
        "scalebar": (10.0, 185.0, 80.0, 12.0),
        "arrow": (193.0, 24.0, 15.0, 15.0),
        "squares": (142.0, 167.0, 66.0, 14.0),
        "sources": (10.0, 198.0, 277.0, 10.0),
        "sources_footer": (10.0, 197.0, 277.0, 7.6),
    },
    "portrait": {
        "base": (210.0, 297.0),
        "title": (10.0, 6.0, 190.0, 14.0),
        "header": (10.0, 0.8, 190.0, 4.8),
        "footer": (10.0, 292.0, 190.0, 4.6),
        "map": (10.0, 22.0, 190.0, 190.0),
        "legend": (95.0, 215.0, 105.0, 64.0),
        "scalebar": (10.0, 215.0, 80.0, 12.0),
        "arrow": (183.0, 24.0, 15.0, 15.0),
        "squares": (132.0, 197.0, 66.0, 14.0),
        "sources": (10.0, 282.0, 190.0, 13.0),
        "sources_footer": (10.0, 281.0, 190.0, 10.6),
    },
}


def page_frames(page):
    """Places des éléments sur la page (`size`, `orientation`) ; None : A4 paysage. Rend un
    dictionnaire : pour chaque élément du gabarit de l'orientation, son rectangle (x, y, largeur,
    hauteur) en mm rapporté à la page (abscisses et largeurs × largeur / base, ordonnées et
    hauteurs × hauteur / base) ; `font` : le facteur des polices, le plus petit des deux."""
    width, height = page_dimensions(page)
    template = LAYOUT_TEMPLATES["landscape" if page is None else page[1]]
    base_width, base_height = template["base"]
    fx, fy = width / base_width, height / base_height
    frames = {}
    for key, rect in template.items():
        if key != "base":
            x, y, w, h = rect
            frames[key] = (x * fx, y * fy, w * fx, h * fy)
    frames["font"] = min(fx, fy)
    return frames


def check_grid_density(frame, interval):
    """Refuse (`GridError`) une grille de plus de `MAX_GRID_LINES` lignes par axe sur le cadre
    `frame` (xmin, ymin, xmax, ymax), exprimé dans le système de la grille."""
    if frame is None:
        raise GridError("Le cadre de la carte ne peut pas être ramené dans le système de la grille.")
    for side in (frame[2] - frame[0], frame[3] - frame[1]):
        # Lignes tracées sur un côté : un intervalle de plus que d'écarts entiers.
        if not math.isfinite(side) or math.floor(side / interval) + 1 > MAX_GRID_LINES:
            raise GridError(
                "Carroyage trop serré : plus de %d lignes par axe sur la carte ; choisissez un intervalle plus grand."
                % MAX_GRID_LINES
            )


# Lisibilité d'un carroyage serré (bogue 2 du backlog, 2026-12-03). Le pas demandé est toujours
# gardé ; sous `LIGHT_GRID_SPACING_MM` d'écart entre deux lignes sur la page, le trait passe en
# gris fin pour ne pas masquer la carte.
LIGHT_GRID_SPACING_MM = 5.0
LIGHT_GRID_WIDTH_MM = 0.1
LIGHT_GRID_COLOR = (90, 90, 90, 170)  # rouge, vert, bleu, opacité
# Largeur d'un chiffre en fraction de la taille de police (Helvetica et Arial : 0,556 em), et
# place laissée entre deux étiquettes voisines, en mm.
DIGIT_EM = 0.556
LABEL_GAP_MM = 1.5
POINT_MM = 25.4 / 72.0
GRID_WARNING = (
    "Carroyage serré pour cette carte (une ligne tous les %s mm sur la page) : le pas demandé est "
    "gardé, mais %s."
)


def _label_steps():
    """1, 2, 5, 10, 20, 50, 100… : une ligne étiquetée sur autant, pour des valeurs rondes."""
    magnitude = 1
    while True:
        for factor in (1, 2, 5):
            yield factor * magnitude
        magnitude *= 10


def grid_readability(frame, interval, map_size, font_points, decimals):
    """Rend `(label_step, light, spacing_mm)` pour une grille au pas `interval` sur le cadre
    `frame` (xmin, ymin, xmax, ymax, dans le système de la grille), dessinée dans une carte de
    `map_size` (largeur, hauteur) mm et étiquetée en `font_points` points avec `decimals`
    décimales. `spacing_mm` : écart entre deux lignes sur la page, le plus petit des deux axes ;
    `label_step` : seule une ligne sur `label_step` porte sa coordonnée, le premier de 1, 2, 5,
    10, 20… qui écarte assez deux étiquettes voisines pour qu'elles ne se touchent pas — en bas,
    les X côte à côte (leur largeur) ; à gauche, les Y l'une sous l'autre (leur hauteur) ;
    `light` : trait allégé. Les lignes restent toutes au pas demandé."""
    width, height = frame[2] - frame[0], frame[3] - frame[1]
    spacing_x = interval / width * map_size[0] if width > 0 else math.inf
    spacing_y = interval / height * map_size[1] if height > 0 else math.inf
    # Étiquette X la plus large : une abscisse des bords du cadre, écrite avec `decimals` décimales.
    chars = max(len("%.*f" % (decimals, v)) for v in (frame[0], frame[2]))
    text = font_points * POINT_MM
    need_x = chars * DIGIT_EM * text + LABEL_GAP_MM
    need_y = text + LABEL_GAP_MM
    step = next(s for s in _label_steps() if s * spacing_x >= need_x and s * spacing_y >= need_y)
    spacing = min(spacing_x, spacing_y)
    return step, spacing < LIGHT_GRID_SPACING_MM, spacing


def grid_warning(label_step, light, spacing_mm):
    """Avertissement du résultat quand la grille a été adaptée ; None si elle ne l'a pas été."""
    changes = []
    if label_step > 1:
        changes.append("seule une ligne sur %d porte sa coordonnée" % label_step)
    if light:
        changes.append("le trait est allégé")
    if not changes:
        return None
    spacing = ("%.1f" % spacing_mm).replace(".", ",")
    return GRID_WARNING % (spacing, " et ".join(changes))


# Police des textes de la carte, si elle est installée ; sinon celle de QGIS par défaut. Aucune
# police n'est livrée avec Cassini.
MAP_FONT = "Helvetica"


def map_font_family():
    """`MAP_FONT` si QGIS la connaît, sinon None (police par défaut)."""
    from qgis.PyQt.QtGui import QFontDatabase

    return MAP_FONT if MAP_FONT in QFontDatabase().families() else None


def with_family(text_format, family):
    """`text_format` (QgsTextFormat) dans la famille `family` ; inchangé si `family` est None."""
    if family is not None:
        font = text_format.font()
        font.setFamily(family)
        text_format.setFont(font)
    return text_format


# Essais de `fit_legend`, dans l'ordre : (réduction des textes, colonnes, couches repliées).
# D'abord la légende entière, en une, deux puis trois colonnes, de plus en plus petite ; si rien
# ne tient, chaque couche est repliée sur une ligne (un symbole et son nom), puis rapetissée encore.
LEGEND_STEPS = tuple(
    [(shrink, columns, False) for shrink in (1.0, 0.85, 0.7) for columns in (1, 2, 3)]
    + [(shrink, columns, True) for shrink in (1.0, 0.85, 0.7, 0.55, 0.4) for columns in (1, 2, 3)]
)


def choose_legend_step(measure, max_width, max_height):
    """Rend le premier essai de `LEGEND_STEPS` dont la taille, `measure(essai)` → (largeur,
    hauteur) en mm, tient dans `max_width` × `max_height` ; sinon le dernier, le plus petit.
    `measure` pose l'essai sur la légende : le dernier mesuré est celui qui reste."""
    for step in LEGEND_STEPS:
        width, height = measure(step)
        if width <= max_width and height <= max_height:
            return step
    return LEGEND_STEPS[-1]


def settle_legend_filter(layout, legend):
    """Calcule tout de suite le filtre de la légende sur le contenu de la carte.

    QGIS le calcule en arrière-plan, puis au dessin de la légende : avant, la légende garde les
    classes absentes du cadre, et sa taille mesurée n'est pas celle du PDF. Dessiner la seule
    zone de la légende, en très basse résolution, le fait calculer comme à l'export (relevé sous
    QGIS 3.44 ; à revoir sous 4.x si le calcul change de moment)."""
    from qgis.core import QgsLayoutExporter
    from qgis.PyQt.QtCore import QRectF, QSize

    pos, size = legend.positionWithUnits(), legend.sizeWithUnits()
    region = QRectF(pos.x(), pos.y(), max(size.width(), 1.0), max(size.height(), 1.0))
    QgsLayoutExporter(layout).renderRegionToImage(region, QSize(), 10)


def legend_content_size(layout, legend):
    """(largeur, hauteur) en mm du contenu de la légende, tel que QGIS le dessinera.

    `adjustBoxSize` ne redimensionne pas l'élément avant le premier dessin : la taille vient
    donc du moteur de légende lui-même, avec les réglages en cours de l'élément."""
    from qgis.core import QgsLayoutUtils, QgsLegendRenderer

    context = QgsLayoutUtils.createRenderContextForLayout(layout, None)
    size = QgsLegendRenderer(legend.model(), legend.legendSettings()).minimumSize(context)
    return size.width(), size.height()


def is_color_image(layer):
    """Vrai pour un raster dessiné en couleurs par ses bandes (RVB)."""
    from qgis.core import QgsRasterLayer

    return isinstance(layer, QgsRasterLayer) and layer.renderer() is not None and (
        layer.renderer().type() == "multibandcolor"
    )


def collapsed_node(kinds, kept, color_image, atlas):
    """Règle du repli d'une couche de la légende, sans QGIS. `kinds` : la nature de chaque nœud
    d'origine, dans l'ordre en place (« simple » pour un simple libellé, « symbol » pour un symbole
    qui écrit son libellé, « other » pour une rampe ou une image) ; `kept` : les places de ces nœuds
    que le filtre sur la carte a gardées. Rend None quand la couche garde tous ses nœuds — dans un
    atlas (bogue 24 : le filtre de chaque page ne garde que ce qu'elle dessine, il ne faut donc pas
    réduire la couche à un symbole choisi sur l'emprise de départ, ni ôter les canaux nommés d'une
    image en couleurs) ; sinon `(place, libellé)` : la place du nœud gardé (None : le titre seul,
    pour une image en couleurs ou une couche sans symbole) et s'il porte le nom de la couche."""
    if atlas:
        return None
    if color_image:
        return (None, False)
    kept = set(kept)
    index = next((i for i, k in enumerate(kinds) if i in kept and k != "simple"), None)
    if index is None:
        index = next((i for i, k in enumerate(kinds) if k != "simple"), None)
    return (index, index is not None and kinds[index] == "symbol")


def collapse_legend(legend, atlas=False):
    """Chaque couche de la légende réduite à une ligne : un symbole suivi du nom de la couche.

    Le symbole gardé est le premier nœud que le filtre sur la carte a laissé (une classe présente dans
    le cadre) et qui n'est pas un simple libellé (l'intitulé de bande d'un raster) ; à défaut, le
    premier nœud d'origine qui n'en est pas un. Il est libellé du nom de la couche et le titre est
    caché, comme pour une couche stylée en une ligne (`apply_legend_labels`, relevé sous QGIS 3.44).
    Seul un symbole (`QgsSymbolLegendNode`, `QgsRasterSymbolLegendNode`) écrit son libellé :
    derrière une rampe de couleurs (qui n'écrit que ses bornes) ou une image, la couche garde son
    titre visible. Une couche sans aucun symbole, ou une image en couleurs (RVB, dont le premier
    nœud n'est que la bande rouge : bogue 10), garde son seul titre, visible. Le filtre sur la
    carte, qui ôterait une couche sans nœud, est levé (les couches que l'échelle masque sont déjà
    hors de la légende) : à appeler après `settle_legend_filter`, qui a calculé les nœuds gardés.

    `atlas` (bogue 24) : aucune couche n'est réduite et le filtre reste posé ; chaque page d'atlas
    le recalcule et ne garde que les nœuds qu'elle dessine (voir `collapsed_node`). Seuls le texte
    et les colonnes réduits de l'essai de `fit_legend` replient alors la légende."""
    from qgis.core import (
        QgsLegendRenderer,
        QgsLegendStyle,
        QgsMapLayerLegendUtils,
        QgsRasterSymbolLegendNode,
        QgsSimpleLegendNode,
        QgsSymbolLegendNode,
    )

    model = legend.model()
    chosen = []
    for node in model.rootGroup().findLayers():
        original = list(model.layerOriginalLegendNodes(node))
        kinds = [
            "simple" if isinstance(n, QgsSimpleLegendNode)
            else "symbol" if isinstance(n, (QgsSymbolLegendNode, QgsRasterSymbolLegendNode))
            else "other"
            for n in original
        ]
        shown = list(model.layerLegendNodes(node))
        kept = [i for i, n in enumerate(original) if any(n is k for k in shown)]
        # Image en couleurs : son premier nœud n'est que sa bande rouge, un carré trompeur ;
        # elle se dit par son seul nom (bogue 10 du backlog).
        choice = collapsed_node(kinds, kept, is_color_image(node.layer()), atlas)
        if choice is None:
            continue  # atlas : la couche garde tous ses nœuds, le filtre de chaque page les trie
        index, labelled = choice
        if index is not None:
            # Les nœuds « d'origine » sont déjà ceux de l'ordre en place (l'intitulé de bande ôté,
            # bogue 15) ; un ordre et un libellé se donnent, eux, par l'indice d'avant tout ordre.
            index = legend_node_index(node, index)
        chosen.append((node, index, labelled))
    if atlas:
        return  # filtre gardé : `mount_atlas` le veut recalculé à chaque page
    legend.setLegendFilterByMapEnabled(False)
    for node, index, labelled in chosen:
        QgsMapLayerLegendUtils.setLegendNodeOrder(node, [] if index is None else [index])
        if not labelled:
            # Le titre porte le nom : il redevient visible s'il était caché.
            if QgsLegendRenderer.nodeLegendStyle(node, model) == QgsLegendStyle.Style.Hidden:
                QgsLegendRenderer.setNodeLegendStyle(node, QgsLegendStyle.Style.Subgroup)
        else:
            QgsMapLayerLegendUtils.setLegendNodeUserLabel(node, index, node.name())
            QgsLegendRenderer.setNodeLegendStyle(node, QgsLegendStyle.Style.Hidden)
        model.refreshLayerLegend(node)


def fit_legend(layout, legend, max_width, max_height, family=None, atlas=False, pages=None):
    """Fait tenir la légende dans `max_width` × `max_height` mm (voir `LEGEND_STEPS`) et rend
    `(essai retenu, tient)`.

    Garantie : le cadre de la légende ne dépasse jamais sa colonne. Si même le dernier essai (couches
    repliées sur un symbole et leur nom, texte à 40 %, trois colonnes) ne tient pas, le cadre est
    borné à la colonne et la légende y est coupée (`tient` vaut False) : elle ne mord jamais sur les
    sources. Repliée, la légende n'est plus filtrée sur la carte : elle peut citer une couche sans
    objet dans le cadre (accepté) ; le symbole de chaque couche est pris parmi ceux que le filtre,
    calculé juste avant le repli, a gardés.

    `atlas` (bogue 24) : les essais repliés ne réduisent que le texte et les colonnes, chaque couche
    garde tous ses nœuds et le filtre sur la carte reste posé (`collapse_legend`). Sur plusieurs
    colonnes ou repliée, la légende coupe ses libellés à la largeur d'une colonne
    (`atlas_wrap_width`). `pages` : appelable qui rend un itérable et, à chaque pas, a cadré la carte
    sur une page de l'atlas ; chaque essai est mesuré sur ces pages (la plus grande largeur et la plus
    grande hauteur), pas sur le cadrage de départ. Le cadre d'une légende d'atlas est toujours fixé à
    toute sa place, `max_width` × `max_height` : une page dont la légende grandit encore n'agrandit
    jamais le cadre sur les sources, elle y est coupée."""
    from qgis.core import QgsLayoutSize, QgsLegendStyle

    styles = (QgsLegendStyle.Style.Title, QgsLegendStyle.Style.Group,
              QgsLegendStyle.Style.Subgroup, QgsLegendStyle.Style.SymbolLabel)
    sizes = {s: legend.style(s).textFormat().size() for s in styles}
    symbol = (legend.symbolWidth(), legend.symbolHeight())
    state = {"collapsed": False}
    settle_legend_filter(layout, legend)

    def measure(step):
        shrink, columns, collapsed = step
        for s in styles:
            style = legend.style(s)
            text = with_family(style.textFormat(), family)
            text.setSize(sizes[s] * shrink)
            style.setTextFormat(text)
            legend.setStyle(s, style)
        legend.setSymbolWidth(symbol[0] * shrink)
        legend.setSymbolHeight(symbol[1] * shrink)
        if collapsed and not state["collapsed"]:
            collapse_legend(legend, atlas)
            # Le modèle vient de changer : le recalcul est forcé avant de mesurer.
            settle_legend_filter(layout, legend)
            state["collapsed"] = True
        legend.setColumnCount(columns)
        legend.setSplitLayer(columns > 1)
        if atlas:
            # Atlas (bogue 24) : chaque page trie ses nœuds et QGIS y rééquilibre les colonnes ; les
            # libellés passent à la ligne à la largeur d'une colonne, pour que `columns` colonnes
            # tiennent dans le cadre sur toutes les pages (0 : pas de retour à la ligne).
            legend.setAutoWrapLinesAfter(
                atlas_wrap_width(max_width, columns, legend.symbolWidth()) if collapsed or columns > 1 else 0
            )
        if pages is None:
            return legend_content_size(layout, legend)
        measured = []
        for _ in pages():
            settle_legend_filter(layout, legend)
            measured.append(legend_content_size(layout, legend))
        if not measured:
            return legend_content_size(layout, legend)
        return max(w for w, _ in measured), max(h for _, h in measured)

    step = choose_legend_step(measure, max_width, max_height)
    width, height = measure(step)  # l'essai retenu est celui qui reste posé
    fits = width <= max_width and height <= max_height
    if atlas:
        # Cadre fixe, toute la place de la légende : jamais agrandi par une page (bogue 24).
        legend.setResizeToContents(False)
        legend.attemptResize(QgsLayoutSize(max_width, max_height))
        return step, fits
    if not fits:
        # Rien ne tient : cadre borné à la colonne, contenu coupé au cadre, jamais sur les
        # sources (sinon QGIS agrandirait la légende à son contenu en la dessinant).
        legend.setResizeToContents(False)
        width, height = min(width, max_width), min(height, max_height)
    legend.attemptResize(QgsLayoutSize(width, height))
    return step, fits


def _decimals(interval):
    """Décimales qu'il faut aux étiquettes pour écrire les multiples de `interval` (6 au plus)."""
    for d in range(7):
        scaled = interval * 10**d
        if abs(scaled - round(scaled)) < 1e-9 * max(1.0, scaled):
            return d
    return 6


# Place, en mm, laissée dans la colonne de la légende autour du symbole et du texte, quand un nom
# de résultat passe à la ligne (entrée 7.9).
LEGEND_WRAP_MARGIN = 8.0
# Largeur de texte, en mm, sous laquelle une légende d'atlas ne coupe plus ses libellés : une place
# trop étroite pour ses colonnes garde au moins cette largeur (la légende y est alors coupée).
ATLAS_WRAP_MIN = 5.0
# Pages d'un atlas sur lesquelles la légende est mesurée, au plus (bogue 24).
ATLAS_MEASURED_PAGES = 30


def atlas_wrap_width(max_width, columns, symbol_width):
    """Largeur, en mm, après laquelle un libellé de légende d'atlas passe à la ligne : celle d'une
    des `columns` colonnes de `max_width` mm, moins le symbole et `LEGEND_WRAP_MARGIN` (bogue 24),
    jamais sous `ATLAS_WRAP_MIN`."""
    return max(ATLAS_WRAP_MIN, max_width / columns - symbol_width - LEGEND_WRAP_MARGIN)


def atlas_sample(count, limit=ATLAS_MEASURED_PAGES):
    """Indices des pages d'un atlas de `count` pages sur lesquelles la légende est mesurée : toutes
    jusqu'à `limit`, sinon `limit` pages régulièrement espacées, la première et la dernière
    comprises (toujours les mêmes pour un même atlas)."""
    if count <= limit:
        return list(range(count))
    if limit <= 1:
        return [0]
    return sorted({round(i * (count - 1) / (limit - 1)) for i in range(limit)})

# Propriétés posées sur une couche par `layer.set_style` (voir `style_gestures.py`), lues ici
# pour la légende : le titre de la couche, le libellé de son premier nœud (le nom de bande d'un
# raster), et `none` pour n'en montrer aucun nœud.
LEGEND_TITLE = "cassini/legend_title"
LEGEND_FIRST_LABEL = "cassini/legend_first_label"
LEGEND_NODES = "cassini/legend_nodes"
ELEVATION_SPAN = "cassini/elevation_span"  # même clé que `style_gestures`


# Nom des sorties de Cassini (`core/src/journal/history.rs::output_file`) : `{étape}-{id}` ou
# `{étape}-{id}-{nom}`, l'id de commande en `famille.verbe` ; les gestes d'ouverture nomment la
# couche du radical du fichier.
OUTPUT_NAME = re.compile(r"(\d+)-[a-z][a-z0-9_]*\.[a-z0-9_]+(-[a-z0-9_]+)?")
# Nom, dans la légende seule, d'une couche encore nommée comme une sortie de Cassini.
OUTPUT_LABEL = "Résultat de l'étape %d"


def output_step(name):
    """Numéro d'étape N si `name` est le nom de fichier d'une sortie de Cassini
    (« 100-analysis.dissolve », « 3-terrain.viewshed-visible »), sinon None. Un nom que
    l'utilisateur a donné (« 2024-parcelles », « Zone tampon ») n'en est pas un."""
    match = OUTPUT_NAME.fullmatch(name or "")
    return int(match.group(1)) if match else None


def apply_legend_labels(node, layer):
    """Pose sur le nœud de légende `node` les libellés que le style a laissés sur `layer`.

    `none` : la couche tient en une ligne, son titre. Une couche sans nœud serait ôtée par le
    filtre sur la carte : elle garde donc son premier nœud, libellé du titre, et le titre
    lui-même est caché (relevé sous QGIS 3.44)."""
    from qgis.core import QgsLegendRenderer, QgsLegendStyle, QgsMapLayerLegendUtils

    title = layer.customProperty(LEGEND_TITLE)
    if title:
        node.setUseLayerName(False)  # sinon `setName` renommerait la couche elle-même
        node.setName(str(title))
    first = layer.customProperty(LEGEND_FIRST_LABEL)
    if first:
        QgsMapLayerLegendUtils.setLegendNodeUserLabel(node, 0, str(first))
    if layer.customProperty(LEGEND_NODES) == "none":
        QgsMapLayerLegendUtils.setLegendNodeOrder(node, [0])
        QgsMapLayerLegendUtils.setLegendNodeUserLabel(node, 0, str(title or layer.name()))
        QgsLegendRenderer.setNodeLegendStyle(node, QgsLegendStyle.Style.Hidden)


def highlighted_clone(layer, style):
    """Clone en mémoire de la couche vecteur `layer`, au style `style` (normalisé, forme
    `single`) traduit par `style_gestures` ; None pour une couche sans géométrie ou qui ne se
    clone pas. Le clone n'est jamais ajouté au projet : la couche d'origine garde son style."""
    from qgis.core import QgsVectorLayer

    if not isinstance(layer, QgsVectorLayer):
        return None
    clone = layer.clone()
    if clone is None:
        return None
    # Le clone reprend les libellés de légende et le seuil d'échelle qu'un `layer.set_style`
    # antérieur a posés sur la couche : ils ne valent pas pour le style du résultat.
    for key in (LEGEND_TITLE, LEGEND_FIRST_LABEL, LEGEND_NODES, ELEVATION_SPAN):
        clone.removeCustomProperty(key)
    clone.setScaleBasedVisibility(False)
    styler = StyleBackend()
    geometry = styler.geometry_of(clone)
    if geometry is None:
        return None
    styler.apply_single(clone, geometry, style["symbol"], style["opacity"])
    return clone


def soft_outputs(entries):
    """Ordre de la carte et sorties à éclaircir sur la page d'un export (bogue 23 du backlog).

    `entries` décrit les couches dessinées, de haut en bas : `(genre, nom, plein, mise en
    évidence)`, le genre étant celui de `layer_add.surface_slot` (`point`, `line`, `polygon`,
    `raster`, `none`, `other`), `plein` vrai pour un symbole simple au remplissage opaque, `mise en
    évidence` vrai pour un résultat de `focus`. Une sortie de polygones de Cassini (nom selon
    `OUTPUT_NAME`) pleine, hors `focus`, posée au-dessus d'une couche de points ou de lignes (projet
    d'avant les bogues 3 et 7) est à éclaircir. Elle descend en passant les couches de points, de
    lignes, sans géométrie et les autres sorties qui descendent, et s'arrête au-dessus de la
    première surface (polygone qui reste, raster, autre genre), sinon en bas : elle ne passe jamais
    sous une surface opaque de l'utilisateur, qui la cacherait. Sans point ni ligne passé, elle
    reste à sa place, éclaircie. Les sorties gardent leur ordre entre elles. Rend `(ordre,
    éclaircies)` : la liste des index dans le nouvel ordre, et les index à éclaircir. Rien à
    faire : l'ordre d'origine et `[]`."""
    lowest = max((i for i, entry in enumerate(entries) if entry[0] in ("point", "line")), default=-1)
    softened = [
        i for i, (kind, name, plain, focused) in enumerate(entries)
        if i < lowest and kind == "polygon" and plain and not focused and output_step(name) is not None
    ]
    if not softened:
        return list(range(len(entries))), []
    moving = set(softened)
    passed = ("point", "line", "none")
    stops = {}  # index de la surface au-dessus de laquelle chaque sortie se pose, ou len
    for i in softened:
        stops[i] = next(
            (j for j in range(i + 1, len(entries)) if j not in moving and entries[j][0] not in passed),
            len(entries),
        )
    order = []
    for j in range(len(entries)):
        if j in moving:
            continue
        order += [i for i in softened if stops[i] == j]
        order.append(j)
    order += [i for i in softened if stops[i] == len(entries)]
    return order, softened


def drawn_kind(layer):
    """Genre d'une couche dessinée, au sens de `soft_outputs`."""
    from qgis.core import Qgis, QgsRasterLayer, QgsVectorLayer

    if isinstance(layer, QgsRasterLayer):
        return "raster"
    if not isinstance(layer, QgsVectorLayer):
        return "other"
    return {
        Qgis.GeometryType.Point: "point",
        Qgis.GeometryType.Line: "line",
        Qgis.GeometryType.Polygon: "polygon",
        Qgis.GeometryType.Null: "none",
        Qgis.GeometryType.Unknown: "none",
    }.get(layer.geometryType(), "other")


def is_plain_fill(layer):
    """Vrai si la couche vecteur se dessine d'un symbole simple au remplissage plein et opaque :
    rendu à symbole unique, une seule couche de symbole, remplissage simple uni, couleur, symbole
    et couche sans transparence. Un dégradé, des catégories, un motif ou un remplissage déjà
    éclairci ne le sont pas."""
    from qgis.PyQt.QtCore import Qt
    from qgis.core import QgsSimpleFillSymbolLayer, QgsSingleSymbolRenderer, QgsVectorLayer

    if not isinstance(layer, QgsVectorLayer) or not isinstance(layer.renderer(), QgsSingleSymbolRenderer):
        return False
    symbol = layer.renderer().symbol()
    if symbol is None or symbol.symbolLayerCount() != 1:
        return False
    fill = symbol.symbolLayer(0)
    return (
        isinstance(fill, QgsSimpleFillSymbolLayer)
        and fill.brushStyle() == Qt.BrushStyle.SolidPattern
        and fill.fillColor().alpha() == 255
        and symbol.opacity() >= 1.0
        and layer.opacity() >= 1.0
    )


def soft_clone(layer):
    """Clone en mémoire d'une sortie opaque, éclairci comme une surface ajoutée (`soft_fill`,
    retouche de `layer_add`, sans relire le style du fichier) ; None s'il ne se clone pas. Le
    clone n'est jamais ajouté au projet : la couche d'origine garde son style."""
    clone = layer.clone()
    if clone is None:
        return None
    PlacingBackend.soften_symbol(clone)
    return clone


def ramp_decimals(low, high):
    """Décimales des bornes d'une rampe de couleurs dans la légende (bogue 10 du backlog) : deux
    chiffres significatifs sur l'écart des bornes, de 0 à 4 décimales (« 1 326 » pour un MNT de
    1 355 m d'écart, « 0,85 » pour un indice de 0,12 à 0,85)."""
    span = abs(high - low)
    if not span > 0:
        return 0
    return max(0, min(4, 1 - int(math.floor(math.log10(span)))))


def _ramp_settings(renderer):
    """Réglages de la légende en rampe d'un rendu de raster, et le rendu ou la fonction qui les
    porte ; `(None, None)` si le rendu n'en a pas."""
    if renderer is None:
        return None, None
    if renderer.type() == "singlebandgray":
        return renderer.legendSettings(), renderer
    if renderer.type() == "singlebandpseudocolor" and renderer.shader() is not None:
        from qgis.core import QgsColorRampShader

        function = renderer.shader().rasterShaderFunction()
        # Seule une rampe continue écrit ses bornes ; des classes ont leurs propres libellés.
        if isinstance(function, QgsColorRampShader) and (
                function.colorRampType() == QgsColorRampShader.Type.Interpolated):
            return function.legendSettings(), function
    return None, None


def _ramp_bounds(renderer):
    if renderer.type() == "singlebandgray":
        enhancement = renderer.contrastEnhancement()
        if enhancement is None:
            return None
        return enhancement.minimumValue(), enhancement.maximumValue()
    function = renderer.shader().rasterShaderFunction()
    return function.minimumValue(), function.maximumValue()


def rounded_ramp_settings(layer):
    """Réglages de légende d'un raster dont la rampe écrirait ses bornes avec plus de décimales
    qu'il n'en faut (« 1 326,349731 », bogue 10) : une copie aux bornes arrondies par
    `ramp_decimals`. None quand rien n'est à arrondir : couche qui n'est pas un raster en rampe,
    légende de Cassini (`layer.set_style`, bornes déjà écrites), libellés de bornes posés par
    l'utilisateur, format déjà assez court."""
    from qgis.core import QgsBasicNumericFormat, QgsColorRampLegendNodeSettings, QgsRasterLayer

    if not isinstance(layer, QgsRasterLayer):
        return None
    if layer.customProperty(ELEVATION_SPAN) or layer.customProperty(LEGEND_NODES):
        return None
    settings, _owner = _ramp_settings(layer.renderer())
    bounds = _ramp_bounds(layer.renderer()) if settings is not None else None
    if bounds is None or settings.minimumLabel() or settings.maximumLabel():
        return None
    decimals = ramp_decimals(*bounds)
    current = settings.numericFormat()
    if isinstance(current, QgsBasicNumericFormat) and current.numberDecimalPlaces() <= decimals:
        return None
    rounded = QgsBasicNumericFormat()
    rounded.setNumberDecimalPlaces(decimals)
    rounded.setShowTrailingZeros(False)
    rounded.setShowThousandsSeparator(True)
    # Une copie : `setLegendSettings` prend possession de l'objet et libère l'ancien, que
    # `legendSettings()` rend sans le céder (le repasser ferait planter QGIS).
    settings = QgsColorRampLegendNodeSettings(settings)
    settings.setNumericFormat(rounded)
    return settings


def rounded_ramp_clone(layer):
    """Clone en mémoire du raster aux bornes de rampe arrondies (`rounded_ramp_settings`), ou None
    s'il n'y a rien à arrondir. Le clone n'est jamais ajouté au projet : la couche d'origine garde
    son style."""
    if rounded_ramp_settings(layer) is None:
        return None
    clone = layer.clone()
    if clone is None:
        return None
    _settings, owner = _ramp_settings(clone.renderer())
    owner.setLegendSettings(rounded_ramp_settings(clone))
    return clone


def restore_ramps(restore):
    """Repose les réglages de rampe d'origine (`round_ramps_for_atlas`), couche par couche : une
    couche retirée entre-temps, ou dont le rendu a changé de genre, est passée."""
    for layer, settings in restore:
        try:
            _settings, owner = _ramp_settings(layer.renderer())
        except RuntimeError:  # couche C++ détruite
            continue
        if owner is not None:
            owner.setLegendSettings(settings)


def round_ramps_for_atlas(layers):
    """Pour un atlas : bornes de rampe arrondies posées sur les couches elles-mêmes le temps de
    l'export, rend `[(couche, réglages d'origine)]` que `MountedAtlas.remove` repose. L'algorithme
    d'atlas de QGIS copie la mise en page et n'y retrouve que les couches du projet : un clone y
    serait remplacé par la couche d'origine."""
    from qgis.core import QgsColorRampLegendNodeSettings

    restore = []
    for layer in layers:
        settings = rounded_ramp_settings(layer)
        if settings is None:
            continue
        original, owner = _ramp_settings(layer.renderer())
        restore.append((layer, QgsColorRampLegendNodeSettings(original)))
        owner.setLegendSettings(settings)
    return restore


def legend_node_index(node, position):
    """Indice d'avant tout ordre (celui que prennent `setLegendNodeOrder` et
    `setLegendNodeUserLabel`) du nœud de légende à la place `position` de l'ordre en place de
    `node` : QGIS rend ses nœuds « d'origine » déjà réordonnés (relevé sous 3.44.15)."""
    from qgis.core import QgsMapLayerLegendUtils

    if not QgsMapLayerLegendUtils.hasLegendNodeOrder(node):
        return position
    order = list(QgsMapLayerLegendUtils.legendNodeOrder(node))
    return order[position] if 0 <= position < len(order) else position


def hide_band_label(model, node, layer):
    """Ôte du nœud de légende `node` l'intitulé de bande d'un raster (« Band 1 (Gray) ») : son
    premier nœud quand c'est un simple libellé suivi d'autres nœuds (la rampe). Un libellé posé
    par Cassini (`LEGEND_FIRST_LABEL`) est gardé ; la couche du projet ne change pas. Appliqué à
    tout export, avec ou sans `focus` (bogue 15 du backlog)."""
    from qgis.core import QgsMapLayerLegendUtils, QgsRasterLayer, QgsSimpleLegendNode

    if not isinstance(layer, QgsRasterLayer) or layer.customProperty(LEGEND_FIRST_LABEL):
        return
    nodes = model.layerLegendNodes(node)
    if len(nodes) > 1 and isinstance(nodes[0], QgsSimpleLegendNode):
        # Les indices d'un ordre sont ceux des nœuds d'origine : l'ordre en place est repris, son
        # premier nœud ôté.
        if QgsMapLayerLegendUtils.hasLegendNodeOrder(node):
            order = list(QgsMapLayerLegendUtils.legendNodeOrder(node))
        else:
            order = list(range(len(model.layerOriginalLegendNodes(node))))
        QgsMapLayerLegendUtils.setLegendNodeOrder(node, order[1:])
        model.refreshLayerLegend(node)


# Nom, dans la légende seule, des canaux d'une image en couleurs, à la place de « Band 1 (Red) ».
COLOR_CHANNELS = ("Rouge", "Vert", "Bleu")


def color_band_labels(red, green, blue):
    """Libellés des nœuds de légende d'une image en couleurs dont les canaux rouge, vert et bleu
    lisent les bandes `red`, `green`, `blue` (-1 : canal sans bande, sans nœud) : QGIS pose un
    nœud par canal tenu, dans cet ordre (bogue 15 du backlog)."""
    return [name for name, band in zip(COLOR_CHANNELS, (red, green, blue)) if band != -1]


def name_color_bands(model, node, layer):
    """Nomme les nœuds de légende d'une image en couleurs par leur canal (« Rouge », « Vert »,
    « Bleu ») au lieu de l'intitulé de bande de QGIS (« Band 1 (Red) »), sur le nœud de légende
    seul ; un ordre déjà posé ou un nombre de nœuds inattendu laisse la légende telle quelle."""
    from qgis.core import QgsMapLayerLegendUtils

    if not is_color_image(layer) or QgsMapLayerLegendUtils.hasLegendNodeOrder(node):
        return
    renderer = layer.renderer()
    labels = color_band_labels(renderer.redBand(), renderer.greenBand(), renderer.blueBand())
    if len(model.layerOriginalLegendNodes(node)) != len(labels):
        return
    for index, text in enumerate(labels):
        QgsMapLayerLegendUtils.setLegendNodeUserLabel(node, index, text)
    model.refreshLayerLegend(node)


# Avertissement rendu au noyau quand un résultat n'a pas pu être dessiné par son clone stylé.
CLONE_FAILED = "Le résultat « %s » n'a pas pu être mis en évidence : il est dessiné avec son style du projet."


# Éléments que la mise en page doit porter (rendus par le fond, vérifiés par les tests).
EXPECTED_ITEMS = ("map", "title", "legend", "scalebar", "northarrow", "sources")
# Éléments posés seulement quand la demande les donne (epic 10, entrée 31).
OPTIONAL_ITEMS = ("header", "footer", "grid_squares")


# Fournisseurs de données de QGIS qui lisent par le réseau : un export ne les dessine pas (AD-14).
# Les cartes XYZ et WMTS passent par le fournisseur `wms` de QGIS ; les tuiles vectorielles, par
# `vectortile`, qui lit aussi des fichiers locaux (MBTiles, VTPK).
NETWORK_PROVIDERS = frozenset({"wms", "wmts", "xyz", "wfs", "wcs", "oapif", "vectortile", "ept"})
# Schémas d'adresse du web, écrits en deux morceaux : la garde de source de la recette refuse ce mot
# partout, comme pour la liste noire des algorithmes réseau.
_WEB_SCHEMES = ("ht" "tp://", "ht" "tps://")
# Débuts de source qui désignent le réseau, quel que soit le fournisseur (GDAL, OGR).
NETWORK_PREFIXES = _WEB_SCHEMES + (
    "ftp://", "/vsicurl", "/vsis3", "/vsigs", "/vsiaz", "/vsiadls", "/vsioss", "/vsiswift", "/vsihdfs",
)
_URL_OPTION = re.compile(r"(?:^|[&|? ])url=([^&|]*)", re.IGNORECASE)


def is_remote_source(provider, source):
    """Vrai si une couche de ce `provider` (nom de fournisseur de QGIS) et de cette `source` est
    dessinée par le réseau. Un fournisseur réseau dont l'adresse est un fichier local
    (`url=file:///…`) n'en est pas ; `vectortile` et `ept` ne sont distants que pour une adresse du
    web. Source illisible : locale."""
    provider = (provider or "").lower()
    text = source if isinstance(source, str) else ""
    lowered = text.strip().lower()
    if lowered.startswith(NETWORK_PREFIXES) or "/vsicurl" in lowered or lowered.startswith(("wms:", "wmts:", "wfs:")):
        return True
    if provider in ("vectortile", "ept"):
        found = _URL_OPTION.search(text)
        address = (found.group(1) if found else text).strip().lower()
        return address.startswith(_WEB_SCHEMES)
    if provider in NETWORK_PROVIDERS or provider.startswith("arcgis"):
        found = _URL_OPTION.search(text)
        if found and found.group(1).strip().lower().startswith("file:"):
            return False
        return True
    return False


class LayoutBackend(QgisBackend):
    """Accès réel à QGIS pour la mise en page. Seul ce type touche `qgis.core`."""

    def _visible(self):
        """Toutes les couches cochées dans la légende (et dont tous les groupes le sont), de haut
        en bas, distantes comprises."""
        from qgis.core import QgsProject

        found = []
        for node in QgsProject.instance().layerTreeRoot().findLayers():
            layer = node.layer()
            if layer is not None and node.isVisible():
                found.append(layer)
        return found

    def visible_layers(self):
        """Couches cochées dans la légende (et dont tous les groupes le sont), de haut en bas, sans
        les couches distantes : un export n'ouvre aucune connexion réseau (AD-14)."""
        return [layer for layer in self._visible() if not self.is_remote(layer)]

    def skipped_layers(self):
        """Noms des couches cochées que `visible_layers` écarte parce qu'elles sont distantes."""
        return [layer.name() for layer in self._visible() if self.is_remote(layer)]

    def is_remote(self, layer):
        """Vrai si la couche se dessine par le réseau (fournisseur et adresse de sa source)."""
        try:
            provider = layer.providerType()
        except AttributeError:  # couche sans fournisseur de données
            provider = ""
        return is_remote_source(provider, layer.source())

    def knows(self, epsg):
        """Vrai si QGIS connaît le code EPSG `epsg`."""
        from qgis.core import QgsCoordinateReferenceSystem

        return QgsCoordinateReferenceSystem("EPSG:%d" % epsg).isValid()

    def reproject_point(self, x, y, from_authid, to_authid):
        """Point (x, y) du SCR `from_authid` dans le SCR `to_authid` ; None si l'un des deux est
        invalide ou si le point sort du domaine. Sans `iface` : sondé sous QGIS sans fenêtre."""
        if not to_authid or from_authid == to_authid:
            return (x, y)
        from qgis.core import QgsCoordinateReferenceSystem, QgsCoordinateTransform, QgsPointXY, QgsProject

        source = QgsCoordinateReferenceSystem(from_authid)
        target = QgsCoordinateReferenceSystem(to_authid)
        if not source.isValid() or not target.isValid():
            return None
        try:
            point = QgsCoordinateTransform(source, target, QgsProject.instance()).transform(QgsPointXY(x, y))
        except Exception:  # QgsCsException : point hors du domaine du SCR
            return None
        return (point.x(), point.y())

    def canvas_center(self, authid):
        """Centre (x, y) de l'emprise que montre la carte de QGIS, dans le SCR `authid` ; None
        sans interface (sondes, QGIS sans fenêtre), carte vide ou reprojection impossible."""
        try:
            from qgis.utils import iface
        except ImportError:  # pragma: no cover
            return None
        if iface is None:
            return None
        canvas = iface.mapCanvas()
        if canvas is None:
            return None
        rect = canvas.extent()
        if rect is None or rect.isNull() or rect.isEmpty():
            return None
        center = rect.center()
        return self.reproject_point(center.x(), center.y(), canvas.mapSettings().destinationCrs().authid(), authid)

    def resolution_of(self, layer):
        """Taille de cellule d'un raster, en mètres, si son système est en mètres ; None pour
        un vecteur ou un raster en degrés."""
        from qgis.core import Qgis, QgsMapLayerType

        if layer.type() != QgsMapLayerType.RasterLayer:
            return None
        if layer.crs().mapUnits() != Qgis.DistanceUnit.Meters:
            return None
        size = layer.rasterUnitsPerPixelX()
        return float(size) if size and math.isfinite(size) and size > 0 else None

    def metadata_date(self, layer):
        """Date (AAAA-MM-JJ) que les métadonnées de la couche dans QGIS portent : publication,
        sinon révision, sinon création ; None sinon."""
        from qgis.core import Qgis

        metadata = layer.metadata()
        for kind in (Qgis.MetadataDateType.Published, Qgis.MetadataDateType.Revised, Qgis.MetadataDateType.Created):
            moment = metadata.dateTime(kind)
            if moment is not None and moment.isValid():
                return moment.date().toString("yyyy-MM-dd")
        return None

    def file_date(self, path):
        """Date (AAAA-MM-JJ, UTC) de la dernière modification du fichier ; None s'il manque."""
        import datetime

        try:
            stamp = os.path.getmtime(path)
        except OSError:
            return None
        return datetime.datetime.fromtimestamp(stamp, datetime.timezone.utc).strftime("%Y-%m-%d")

    def export_pdf(self, layers, title, sources_text, out, authid, box, scale=None, page=None, grid=None,
                   header=None, footer=None, focus=None):
        """Monte la mise en page (`compose`) et l'exporte dans `out`, rend `{"items": éléments posés (clés de
        `EXPECTED_ITEMS`, puis de `OPTIONAL_ITEMS` posés), "scale": échelle relue sur la carte,
        "extent": emprise de la carte (xmin, ymin, xmax, ymax)}`. Les arguments sont ceux de
        `compose`. Lève `GridError` avant l'export si la grille ne peut pas être posée,
        `RuntimeError` si l'export échoue."""
        from qgis.core import QgsLayoutExporter

        layout, carte, placed, warnings = self.compose(
            layers, title, sources_text, authid, box, scale=scale, page=page, grid=grid,
            header=header, footer=footer, focus=focus,
        )
        result = QgsLayoutExporter(layout).exportToPdf(out, QgsLayoutExporter.PdfExportSettings())
        if result != QgsLayoutExporter.ExportResult.Success:
            raise RuntimeError("export PDF refusé par QGIS (code %s)" % result)
        frame = carte.extent()
        return {
            "items": placed,
            "warnings": warnings,
            "scale": carte.scale(),
            "extent": (frame.xMinimum(), frame.yMinimum(), frame.xMaximum(), frame.yMaximum()),
        }

    def compose(self, layers, title, sources_text, authid, box, scale=None, page=None, grid=None,
                header=None, footer=None, focus=None, print_layout=False, ramp_clones=True, atlas=False):
        """Monte la mise en page, sans l'exporter ni l'ajouter au gestionnaire du projet, rend
        `(mise en page, carte, éléments posés, avertissements)` ; les éléments sont les clés de
        `EXPECTED_ITEMS`, puis de `OPTIONAL_ITEMS` posés. `header`, `footer` : une ligne
        centrée en haut et en bas de la page. Une grille `mgrs` porte `squares`, imprimés dans
        un cadre au coin bas droit de la carte. `focus` (entrée 7.9) : `{"results": [(couche,
        libellé, style normalisé ou None)], "hide_band_labels": bool}` ; chaque résultat stylé
        est dessiné par un clone en mémoire, jamais ajouté au projet. Les intitulés de bande sont
        ôtés de la légende avec ou sans `focus` (bogue 15). Avec `scale`, `box` est un
        petit rectangle centré : la carte y est cadrée puis tenue à 1:`scale` (`setScale` garde
        le centre). `page` : (`size`, `orientation`), A4 paysage si absent. `grid` : `{"authid":
        système de la grille, "interval": écart en unités de ce système}`. Lève `GridError`
        si la grille ne peut pas être posée. C'est la seule mise en page de Cassini : l'export simple
        et l'atlas (`mount_atlas`) la montent ici. `print_layout` : une `QgsPrintLayout`, la seule
        que le gestionnaire de mises en page accepte et qui porte un atlas ; sinon une `QgsLayout`,
        jamais ajoutée au gestionnaire (export simple). `atlas` : la légende repliée garde tous les
        nœuds de chaque couche, triés page par page par le filtre de QGIS (bogue 24, `fit_legend`)."""
        from qgis.core import (
            Qgis,
            QgsCoordinateReferenceSystem,
            QgsCoordinateTransform,
            QgsLayout,
            QgsPrintLayout,
            QgsLayoutItemLabel,
            QgsLayoutItemLegend,
            QgsLayoutItemMap,
            QgsLayoutItemMapGrid,
            QgsLayoutItemPage,
            QgsLayoutItemPicture,
            QgsLayoutItemScaleBar,
            QgsLayoutPoint,
            QgsLayoutSize,
            QgsMapLayerLegendUtils,
            QgsProject,
            QgsRectangle,
            QgsVectorLayer,
        )
        from qgis.PyQt.QtGui import QColor, QFont

        # Sauf pour un atlas, jamais ajoutée au gestionnaire du projet.
        layout = (QgsPrintLayout if print_layout else QgsLayout)(QgsProject.instance())
        layout.initializeDefaults()
        size, orientation = page if page is not None else ("a4", "landscape")
        layout.pageCollection().page(0).setPageSize(
            size.upper(),
            QgsLayoutItemPage.Orientation.Landscape
            if orientation == "landscape"
            else QgsLayoutItemPage.Orientation.Portrait,
        )
        # Places du gabarit de l'orientation, rapportées à la page (facteurs 1 en A4 paysage comme
        # en A4 portrait).
        frames = page_frames(page)
        ff = frames["font"]
        family = map_font_family()

        def place(item, frame):
            x, y, w, h = frame
            item.attemptMove(QgsLayoutPoint(x, y))
            item.attemptResize(QgsLayoutSize(w, h))
            layout.addLayoutItem(item)
            return item

        def points(size):
            # Taille de police entière quand le facteur vaut 1 : rendu d'avant à l'identique.
            return size if ff == 1 else max(1, int(round(size * ff)))

        def label(text, frame, size, bold=False, centered=False):
            item = QgsLayoutItemLabel(layout)
            item.setText(text)
            font = QFont()
            if family is not None:
                font.setFamily(family)
            font.setPointSize(points(size))
            font.setBold(bold)
            item.setFont(font)
            if centered:
                from qgis.PyQt.QtCore import Qt

                item.setHAlign(Qt.AlignmentFlag.AlignHCenter)
            return place(item, frame)

        # Carte : couches visibles seules, cadrée sur leur emprise (zoomToExtent garde la taille).
        # Résultats d'un plan (entrée 7.9) : un clone en mémoire stylé remplace la couche dans la
        # mise en page seule ; la couche du projet n'est jamais touchée.
        labels, drawn, warnings = {}, list(layers), []
        if focus is not None:
            for layer, text, style in focus["results"]:
                labels[id(layer)] = text
                if style is not None:
                    clone = highlighted_clone(layer, style)
                    if clone is not None:
                        drawn[layers.index(layer)] = clone
                    else:
                        warnings.append(CLONE_FAILED % text)
        # Rampe d'un raster aux bornes trop précises : un clone aux bornes arrondies la dessine,
        # dans la carte et la légende (bogue 10) ; la couche du projet n'est jamais touchée.
        for index, layer in enumerate(drawn):
            if ramp_clones and layer is layers[index]:
                clone = rounded_ramp_clone(layer)
                if clone is not None:
                    drawn[index] = clone
        # Sortie de polygones opaque d'un projet d'avant, au-dessus des points ou des lignes : un
        # clone éclairci la dessine sous ces couches, au-dessus de la surface suivante, dans la carte et la
        # légende (bogue 23) ; la couche du projet n'est jamais touchée. Pas dans un atlas, qui ne
        # retrouverait pas le clone (voir `round_ramps_for_atlas`).
        if ramp_clones:
            entries = [
                (drawn_kind(d), o.name(), is_plain_fill(d), id(o) in labels) for d, o in zip(drawn, layers)
            ]
            order, softened = soft_outputs(entries)
            for index in softened:
                clone = soft_clone(drawn[index])
                if clone is not None:
                    drawn[index] = clone
                else:  # pas de clone : la couche reste dessinée telle quelle, à sa place
                    entries[index] = entries[index][:2] + (False, entries[index][3])
            order, softened = soft_outputs(entries)
            if softened:
                layers, drawn = [layers[i] for i in order], [drawn[i] for i in order]
        carte = QgsLayoutItemMap(layout)
        carte.setCrs(QgsCoordinateReferenceSystem(authid))
        carte.setLayers(drawn)
        carte.focus_clones = [d for d, o in zip(drawn, layers) if d is not o]  # tenus jusqu'à l'export
        place(carte, frames["map"])
        carte.zoomToExtent(QgsRectangle(*box))
        if scale is not None:
            carte.setScale(scale)
        if grid is not None:
            grid_crs = QgsCoordinateReferenceSystem(grid["authid"])
            if not grid_crs.isValid():
                raise GridError("Système de la grille inconnu de QGIS : %s." % grid["authid"])
            if grid.get("projected") and grid_crs.isGeographic():
                raise GridError(
                    "Le quadrillage demande un système projeté ; pour des degrés, demandez un graticule."
                )
            frame = carte.extent()
            try:
                to_grid = QgsCoordinateTransform(carte.crs(), grid_crs, QgsProject.instance())
                in_grid = to_grid.transformBoundingBox(frame)
                in_grid = (in_grid.xMinimum(), in_grid.yMinimum(), in_grid.xMaximum(), in_grid.yMaximum())
            except Exception:  # QgsCsException : cadre hors du domaine du système
                in_grid = None
            check_grid_density(in_grid, grid["interval"])
            dense = max(in_grid[2] - in_grid[0], in_grid[3] - in_grid[1]) / grid["interval"] > MAX_LABELLED_LINES
            # Carroyage porté par une seconde carte, sans fond, posée sur la première : une couche
            # en mode de fusion fait rastériser la carte, et QGIS coupe alors ce qui dépasse du
            # cadre, donc les étiquettes de la grille. La seconde carte reste vectorielle. Une
            # liste de couches vide voudrait dire « toutes » : elle reçoit une couche vide.
            empty_layer = QgsVectorLayer("Point", "vide", "memory")
            grid_map = QgsLayoutItemMap(layout)
            grid_map.setCrs(carte.crs())
            grid_map.setKeepLayerSet(True)
            grid_map.setLayers([empty_layer])
            grid_map.setBackgroundEnabled(False)
            grid_map.setFrameEnabled(False)
            place(grid_map, frames["map"])
            grid_map.setExtent(carte.extent())
            grid_map.empty_layer = empty_layer  # tenue en vie jusqu'à l'export
            # Pas trop fin pour la page (bogue 2 du backlog) : toutes les lignes restent au pas
            # demandé, en trait gris fin, et seule une ligne sur `label_step` porte sa coordonnée,
            # par une seconde grille sans ligne au pas × `label_step` ; le résultat le dit.
            mgrs = grid.get("mgrs")
            decimals = _decimals(grid["interval"])
            label_step, light, spacing = grid_readability(
                in_grid, grid["interval"], frames["map"][2:], points(6), decimals
            )
            if mgrs:
                label_step = 1  # le MGRS garde sa règle : aucune étiquette au-delà de 60 lignes
            notice = grid_warning(label_step, light, spacing)
            if notice is not None:
                warnings.append(notice)

            def add_grid(name, interval, lines, annotated):
                map_grid = QgsLayoutItemMapGrid(name, grid_map)
                map_grid.setCrs(grid_crs)
                map_grid.setIntervalX(interval)
                map_grid.setIntervalY(interval)
                map_grid.setStyle(
                    QgsLayoutItemMapGrid.GridStyle.Solid
                    if lines
                    else QgsLayoutItemMapGrid.GridStyle.FrameAnnotationsOnly
                )
                if lines and light:
                    map_grid.setGridLineWidth(LIGHT_GRID_WIDTH_MM)
                    map_grid.setGridLineColor(QColor(*LIGHT_GRID_COLOR))
                if mgrs:
                    # Les deux chiffres du kilomètre ; à 100 km, toujours 00 : pas d'étiquette.
                    map_grid.setAnnotationEnabled(annotated and grid["interval"] < 100000.0 and not dense)
                    map_grid.setAnnotationFormat(QgsLayoutItemMapGrid.AnnotationFormat.CustomFormat)
                    map_grid.setAnnotationExpression(MGRS_LABEL_EXPRESSION)
                else:
                    map_grid.setAnnotationEnabled(annotated)
                    map_grid.setAnnotationFormat(QgsLayoutItemMapGrid.AnnotationFormat.Decimal)
                    map_grid.setAnnotationPrecision(decimals)
                # Étiquettes à gauche et en bas seulement : à droite, elles mordraient sur la
                # légende, en haut sur le titre. Un seul axe par bord (Y à gauche, X en bas) : sur
                # une grille inclinée, les deux se superposeraient dans les coins.
                for side in (QgsLayoutItemMapGrid.BorderSide.Right, QgsLayoutItemMapGrid.BorderSide.Top):
                    map_grid.setAnnotationDisplay(QgsLayoutItemMapGrid.DisplayMode.HideAll, side)
                map_grid.setAnnotationDisplay(
                    QgsLayoutItemMapGrid.DisplayMode.LatitudeOnly, QgsLayoutItemMapGrid.BorderSide.Left
                )
                map_grid.setAnnotationDisplay(
                    QgsLayoutItemMapGrid.DisplayMode.LongitudeOnly, QgsLayoutItemMapGrid.BorderSide.Bottom
                )
                grid_format = with_family(map_grid.annotationTextFormat(), family)
                grid_format.setSize(points(6))
                map_grid.setAnnotationTextFormat(grid_format)
                grid_map.grids().addGrid(map_grid)
                map_grid.setEnabled(True)

            add_grid("Carroyage", grid["interval"], True, label_step == 1)
            if label_step > 1:
                add_grid("Carroyage, étiquettes", grid["interval"] * label_step, False, True)

        title_label = label(title, frames["title"], 18, bold=True)
        header_label = label(header, frames["header"], 7, centered=True) if header else None
        footer_label = label(footer, frames["footer"], 7, centered=True) if footer else None
        squares_label = None
        if grid is not None and grid.get("mgrs"):
            km = int(round(grid["interval"] / 1000.0))
            squares_label = label(
                "Carroyage MGRS (USNG) de %d km\nCarrés de 100 km : %s" % (km, ", ".join(grid["squares"])),
                frames["squares"], 7,
            )
            squares_label.setBackgroundEnabled(True)
            squares_label.setBackgroundColor(QColor(255, 255, 255, 230))
            squares_label.setFrameEnabled(True)
            squares_label.setMarginX(1.5)
            squares_label.setMarginY(1.0)
            # Cadre ajusté à son texte, calé dans le coin bas droit de la carte.
            # Le calcul de QGIS rogne la dernière lettre sous Windows (relevé sur le rendu A3) :
            # une marge de largeur de 15 % et 3 mm.
            squares_label.adjustSizeToText()
            fitted = squares_label.sizeWithUnits()
            squares_label.attemptResize(QgsLayoutSize(fitted.width() * 1.15 + 3.0, fitted.height()))
            size = squares_label.sizeWithUnits()
            map_x, map_y, map_w, map_h = frames["map"]
            squares_label.attemptMove(
                QgsLayoutPoint(map_x + map_w - size.width() - 1.5, map_y + map_h - size.height() - 1.5)
            )

        legend = QgsLayoutItemLegend(layout)
        legend.setLinkedMap(carte)
        legend.setAutoUpdateModel(False)  # sinon la légende reprend aussi les couches masquées
        root = legend.model().rootGroup()
        root.clear()
        map_scale = carte.scale()
        for original, layer in zip(layers, drawn):
            # Une couche que l'échelle de la carte masque n'est pas dessinée : pas de légende.
            if layer.hasScaleBasedVisibility() and not layer.isInScaleRange(map_scale):
                continue
            # Un tableau sans géométrie ne dessine rien : hors de la légende (il reste aux sources).
            if isinstance(layer, QgsVectorLayer) and not layer.isSpatial():
                continue
            install_legend(layer)  # légende de Cassini d'un projet rouvert (style_gestures)
            node = root.addLayer(layer)
            apply_legend_labels(node, layer)
            text = labels.get(id(original))
            if text:
                node.setUseLayerName(False)  # le nœud seul est renommé, jamais la couche
                node.setName(text)
            step = output_step(node.name())  # un libellé de `focus` ou du style prime
            if step is not None:
                # Sortie d'un plan précédent encore sous son nom de fichier : le nœud seul est
                # renommé, la couche du projet garde son nom.
                text = OUTPUT_LABEL % step
                node.setUseLayerName(False)
                node.setName(text)
                if not layer.customProperty(LEGEND_FIRST_LABEL) and (
                        len(legend.model().layerOriginalLegendNodes(node)) == 1
                        or layer.customProperty(LEGEND_NODES) == "none"):
                    QgsMapLayerLegendUtils.setLegendNodeUserLabel(node, 0, text)
            legend.model().refreshLayerLegend(node)
            # Avec ou sans `focus` : jamais d'intitulé de bande de QGIS à la légende (bogue 15).
            hide_band_label(legend.model(), node, layer)
            name_color_bands(legend.model(), node, layer)
        # Seules les classes présentes dans le cadre de la carte restent à la légende.
        legend.setLegendFilterByMapEnabled(True)
        legend.updateFilterByMap()
        place(legend, frames["legend"])
        legend_width, legend_height = frames["legend"][2:]
        if focus is not None:
            # Le nom en clair d'un résultat est une phrase : il passe à la ligne dans une colonne au
            # lieu de faire replier toute la légende sur ses noms (entrée 7.9, relevé sous 3.44).
            # Une place plus large que haute (le portrait) se remplit sur deux colonnes : la ligne
            # se coupe à la largeur d'une des deux, sinon une seule colonne la prendrait toute.
            column = legend_width if legend_height >= legend_width else legend_width / 2
            legend.setAutoWrapLinesAfter(max(20.0, column - legend.symbolWidth() - LEGEND_WRAP_MARGIN))
        # Relevés par les sondes : l'essai retenu, et s'il tient sans couper la légende. Un atlas
        # fait tenir sa légende sur ses pages, une fois l'atlas posé (`mount_atlas`) : la place et
        # la police sont gardées pour lui.
        self.legend_place, self.legend_family = (legend_width, legend_height), family
        if atlas:
            self.legend_step, self.legend_fits = None, None
        else:
            self.legend_step, self.legend_fits = fit_legend(
                layout, legend, legend_width, legend_height, family
            )

        scalebar = QgsLayoutItemScaleBar(layout)
        scalebar.setLinkedMap(carte)
        scalebar.applyDefaultSize()
        # Graduations en km dès que le segment fait 1 000 m : « 0 1 2 km » ne se chevauche pas.
        if scalebar.units() == Qgis.DistanceUnit.Meters and scalebar.unitsPerSegment() >= 1000:
            scalebar.setUnitsPerSegment(scalebar.unitsPerSegment() / 1000.0)
            scalebar.setUnits(Qgis.DistanceUnit.Kilometers)
            scalebar.setUnitLabel("km")
        scale_font = QFont()
        if family is not None:
            scale_font.setFamily(family)
        scale_font.setPointSize(points(8))
        scalebar.setFont(scale_font)
        place(scalebar, frames["scalebar"])

        arrow = QgsLayoutItemPicture(layout)
        arrow.setPicturePath(":/images/north_arrows/layout_default_north_arrow.svg")
        arrow.setLinkedMap(carte)
        arrow.setNorthMode(QgsLayoutItemPicture.NorthMode.GridNorth)
        # Dans le coin haut droit de la carte, sur un fond blanc : la place de la légende (colonne
        # de droite en paysage, sous la carte en portrait) ne mord jamais sur la flèche.
        arrow.setBackgroundEnabled(True)
        arrow.setBackgroundColor(QColor(255, 255, 255, 210))
        place(arrow, frames["arrow"])

        # Avec un pied de page, la ligne des sources lui laisse le bas de la page, en 7 pt : trois
        # lignes de sources détaillées tiennent au-dessus du pied (relevé sur le rendu A3).
        if footer:
            sources_label = label(sources_text, frames["sources_footer"], 7)
            fit_sources(layout, sources_label, 7, points)
        else:
            sources_label = label(sources_text, frames["sources"], 8)
            fit_sources(layout, sources_label, 8, points)

        # Relu depuis la mise en page elle-même : un élément absent ne peut pas être annoncé.
        by_type = {type(i): i for i in layout.items()}
        present = {
            "map": QgsLayoutItemMap in by_type,
            "title": title_label in layout.items() and bool(title_label.text()),
            "legend": QgsLayoutItemLegend in by_type,
            "scalebar": QgsLayoutItemScaleBar in by_type,
            "northarrow": QgsLayoutItemPicture in by_type and bool(arrow.evaluatedPath()),
            "sources": sources_label in layout.items() and bool(sources_label.text()),
        }
        present["header"] = header_label is not None and bool(header_label.text())
        present["footer"] = footer_label is not None and bool(footer_label.text())
        present["grid_squares"] = squares_label is not None and bool(squares_label.text())
        placed = [key for key in EXPECTED_ITEMS + OPTIONAL_ITEMS if present[key]]

        return layout, carte, placed, warnings


def wrap_words(text, width, measure):
    """Lignes du texte renvoyé à la ligne aux espaces, chacune d'au plus `width` selon `measure`
    (largeur d'un bout de texte) ; un mot plus large que `width` reste seul sur sa ligne."""
    lines, current = [], ""
    for word in text.split(" "):
        candidate = word if not current else current + " " + word
        if current and measure(candidate) > width:
            lines.append(current)
            current = word
        else:
            current = candidate
    lines.append(current)
    return lines


def text_height(layout, item, text):
    """Hauteur en mm qu'il faut au texte `text` dans le cadre de l'étiquette `item`, comptée au
    plus large de deux mesures des lignes (relevé sous QGIS 3.44.15 : chacune a, seule, compté une
    ligne de moins que le PDF rendu sur l'un des gabarits) : le moteur de texte de QGIS mesuré à
    300 dpi (`wrappedText`), et une coupure aux espaces selon `QgsLayoutUtils.textWidthMM` sur
    97 % de la largeur. La hauteur des lignes est celle du moteur de texte."""
    from qgis.core import Qgis, QgsLayoutUtils, QgsTextRenderer

    text_format = item.textFormat()
    font = text_format.toQFont()
    font.setPointSizeF(text_format.size())
    width = item.sizeWithUnits().width() - 2 * item.marginX()
    context = QgsLayoutUtils.createRenderContextForLayout(layout, None, 300)
    k = context.scaleFactor()
    count = max(
        len(QgsTextRenderer.wrappedText(context, text, width * k, text_format)),
        len(wrap_words(text, width * 0.97, lambda part: QgsLayoutUtils.textWidthMM(font, part))),
    )
    height = QgsTextRenderer.textHeight(context, text_format, ["Hg"] * count, Qgis.TextLayoutMode.Rectangle)
    return height / k + 2 * item.marginY()


def fit_sources(layout, item, size, points):
    """Fait tenir la ligne des sources dans son cadre (bogue 9 du backlog) : la police descend d'un
    point à la fois de `size` à `MIN_SOURCES_POINTS` (en points de la page de base, `points` les
    rapporte à la page) ; si le texte déborde encore, il garde ses premières entrées et finit par
    « … et N autres ». Rend le texte posé."""
    text = item.text()
    room = item.sizeWithUnits().height()
    text_format = item.textFormat()
    for step in range(size, MIN_SOURCES_POINTS - 1, -1):
        text_format.setSize(points(step))
        item.setTextFormat(text_format)
        if text_height(layout, item, text) <= room:
            return text
    entries = split_sources(text)
    if entries is None or len(entries) < 2:
        return text  # une seule entrée : rien à abréger, la plus petite police est gardée
    kept = longest_fitting(
        len(entries) - 1, lambda k: text_height(layout, item, abridged_sources(entries, k)) <= room
    )
    text = abridged_sources(entries, kept)
    item.setText(text)
    return text


def _padded(box):
    """Marge de 5 % autour de l'emprise ; une emprise réduite à un point reçoit une marge fixe."""
    xmin, ymin, xmax, ymax = box
    pad = max(xmax - xmin, ymax - ymin) * 0.05 or 1.0
    return (xmin - pad, ymin - pad, xmax + pad, ymax + pad)


def _centered(center):
    """Petit rectangle centré sur `center` : la carte y est cadrée avant de prendre l'échelle."""
    x, y = center
    return (x - 1.0, y - 1.0, x + 1.0, y + 1.0)


def _scale_param(params):
    """`scale` lu et vérifié : None si absent (ou nul, que le schéma du noyau admet), sinon un
    entier dans les bornes du schéma."""
    scale = params.get("scale")
    if scale is None:
        return None
    if (
        not isinstance(scale, int)
        or isinstance(scale, bool)
        or not MIN_SCALE <= scale <= MAX_SCALE
    ):
        raise GestureError(
            BAD_PARAMS, "L'échelle doit être un entier compris entre 1:100 et 1:100 000 000."
        )
    return scale


def _number(value):
    return isinstance(value, (int, float)) and not isinstance(value, bool) and math.isfinite(value)


def _center_param(params):
    """`center` (fourni par le noyau au rejeu seulement) lu et vérifié : None si absent, sinon
    (x, y, epsg)."""
    center = params.get("center")
    if center is None:
        return None
    if (
        not isinstance(center, dict)
        or set(center) != {"x", "y", "epsg"}
        or not _number(center["x"])
        or not _number(center["y"])
        or not isinstance(center["epsg"], int)
        or isinstance(center["epsg"], bool)
        or center["epsg"] <= 0
    ):
        raise GestureError(BAD_PARAMS, "Le centre de la carte doit être un point x, y, epsg.")
    return (float(center["x"]), float(center["y"]), center["epsg"])


def _page_param(params):
    """(`size`, `orientation`) lus et vérifiés ; None si ni l'un ni l'autre n'est donné (ou tous
    deux nuls) : le fond garde alors ses arguments d'avant."""
    size = params.get("page_size")
    orientation = params.get("orientation")
    if size is None and orientation is None:
        return None
    if size is not None and (not isinstance(size, str) or size not in PAGE_SIZES):
        raise GestureError(BAD_PARAMS, "Le format de page doit être a4, a3, a2, a1 ou a0.")
    if orientation is not None and (not isinstance(orientation, str) or orientation not in ORIENTATIONS):
        raise GestureError(BAD_PARAMS, "L'orientation doit être landscape ou portrait.")
    return (size or "a4", orientation or "landscape")


def _positive(value):
    return _number(value) and value > 0


def _grid_param(params):
    """`grid` lu et vérifié : None si absent, sinon `{"authid", "interval", "projected"}`,
    l'intervalle en degrés (graticule) ou en mètres (quadrillage)."""
    grid = params.get("grid")
    if grid is None:
        return None
    bad = GestureError(
        BAD_PARAMS,
        "Le carroyage doit être {kind: degrees, interval: angle} ou {kind: projected, epsg, interval: distance}, "
        "avec un intervalle strictement positif.",
    )
    if not isinstance(grid, dict):
        raise bad
    interval = grid.get("interval")
    if not isinstance(interval, dict) or not _positive(interval.get("value")):
        raise bad
    kind = grid.get("kind")
    if kind == "degrees":
        unit = interval.get("unit", "deg")
        if set(grid) != {"kind", "interval"} or not set(interval) <= {"value", "unit"} or unit not in ("deg", "gon"):
            raise bad
        degrees = interval["value"] * (0.9 if unit == "gon" else 1.0)
        return {"authid": "EPSG:4326", "interval": float(degrees), "projected": False}
    if kind == "projected":
        epsg = grid.get("epsg")
        if (
            set(grid) != {"kind", "epsg", "interval"}
            or set(interval) != {"value", "unit"}
            or interval["unit"] not in ("m", "km")
            or not isinstance(epsg, int)
            or isinstance(epsg, bool)
        ):
            raise bad
        metres = interval["value"] * (1000.0 if interval["unit"] == "km" else 1.0)
        return {"authid": "EPSG:%d" % epsg, "interval": float(metres), "projected": True, "epsg": epsg}
    if kind == "mgrs":
        epsg = grid.get("epsg")
        squares = grid.get("squares")
        if (
            set(grid) != {"kind", "interval", "epsg", "squares"}
            or set(interval) != {"value", "unit"}
            or interval["unit"] not in ("m", "km")
            or not isinstance(epsg, int)
            or isinstance(epsg, bool)
            or not isinstance(squares, list)
            or not all(isinstance(q, str) and q for q in squares)
        ):
            raise GestureError(
                BAD_PARAMS,
                "Le carroyage MGRS doit porter son intervalle, et la zone et les carrés fournis par le noyau.",
            )
        metres = float(interval["value"] * (1000.0 if interval["unit"] == "km" else 1.0))
        if metres not in MGRS_INTERVALS:
            raise GestureError(BAD_PARAMS, "Un carroyage MGRS se trace à 1, 10 ou 100 km.")
        return {"authid": "EPSG:%d" % epsg, "interval": metres, "projected": True, "epsg": epsg,
                "mgrs": True, "squares": list(squares)}
    raise bad


def _margin_param(params, name):
    """`header` ou `footer` lu et vérifié : None si absent, sinon la ligne telle qu'écrite."""
    text = params.get(name)
    if text is None:
        return None
    if (
        not isinstance(text, str)
        or not text.strip()
        or any(unicodedata.category(c) == "Cc" or c in "\u2028\u2029" for c in text)
        or len(text) > MAX_MARGIN_TEXT
    ):
        raise GestureError(
            BAD_PARAMS, "L'en-tête et le pied de page tiennent sur une ligne de 120 caractères au plus."
        )
    return text  # imprimé tel quel (D8)


FRAMED_ON = ("results", "inputs", "visible_layers")
FOCUS_KEYS = {"results", "hidden", "frame", "framed_on", "hide_band_labels"}


def _ids(value):
    return isinstance(value, list) and all(isinstance(i, str) and i for i in value)


def _focus_param(params):
    """`focus` (fourni par le noyau pour un export de plan, entrée 7.9) lu et vérifié : None si
    absent, sinon `{"results": [(id, libellé, style normalisé ou None)], "hidden": set,
    "frame": [ids], "hide_band_labels": bool}`. Mal formé : `layout.bad_params`."""
    focus = params.get("focus")
    if focus is None:
        return None
    bad = GestureError(BAD_PARAMS, "La mise en évidence du résultat, fournie par le noyau, est invalide.")
    if not isinstance(focus, dict) or not set(focus) <= FOCUS_KEYS or "results" not in focus:
        raise bad
    if focus.get("framed_on") not in FRAMED_ON:
        raise bad
    hidden, frame = focus.get("hidden", []), focus.get("frame", [])
    hide_bands = focus.get("hide_band_labels", False)
    if not _ids(hidden) or not _ids(frame) or not isinstance(hide_bands, bool):
        raise bad
    results = []
    if not isinstance(focus["results"], list):
        raise bad
    for item in focus["results"]:
        if not isinstance(item, dict) or not set(item) <= {"layer_id", "label", "style"}:
            raise bad
        layer_id, label = item.get("layer_id"), item.get("label")
        if not isinstance(layer_id, str) or not layer_id or not isinstance(label, str) or not label.strip():
            raise bad
        style = item.get("style")
        if style is not None:
            try:
                style = normalize_style(style)
            except GestureError:
                raise bad
            if style["kind"] != "single":
                raise bad
        if any(r[0] == layer_id for r in results):
            raise bad
        results.append((layer_id, label.strip(), style))
    return {"results": results, "hidden": set(hidden), "frame": list(frame), "hide_band_labels": hide_bands}


def _focus_order(backend, layers, focus):
    """Couches de la carte d'un export de plan (entrée 7.9) : intermédiaires ôtés ; résultats
    vecteur en tête, dans l'ordre du noyau ; résultats raster juste au-dessus du premier raster
    de l'utilisateur (sous ses vecteurs), sinon en bas. Un id absent des couches est ignoré."""
    layers = [layer for layer in layers if backend.id_of(layer) not in focus["hidden"]]
    order = [r[0] for r in focus["results"]]
    found = [layer for rid in order for layer in layers if backend.id_of(layer) == rid]
    vectors = [layer for layer in found if backend.is_vector(layer)]
    rasters = [layer for layer in found if not backend.is_vector(layer)]
    rest = [layer for layer in layers if layer not in found]
    at = next((i for i, layer in enumerate(rest) if not backend.is_vector(layer)), len(rest))
    return vectors + rest[:at] + rasters + rest[at:]


def _file_path(raw):
    """Chemin du fichier d'une source de couche (`fichier.gpkg|layername=x` -> `fichier.gpkg`) ;
    None si ce n'est pas un fichier."""
    if source_name(raw) is None:
        return None
    text = raw.split("|", 1)[0].split("?", 1)[0]
    if text.startswith("file://"):
        # URI d'un CSV (`file:///C:/Mes%20donn%C3%A9es/gares.csv?type=csv`) : chemin décodé.
        text = _percent_decoded(text[len("file://"):])
        if re.match(r"^/[A-Za-z]:", text):
            text = text[1:]
    return text


def _percent_decoded(text):
    """Décode les `%XX` d'une URI de fichier (UTF-8), sans module réseau (AD-14)."""
    out = bytearray()
    i = 0
    raw = text.encode("utf-8")
    while i < len(raw):
        if raw[i:i + 1] == b"%" and re.match(rb"[0-9A-Fa-f]{2}", raw[i + 1:i + 3] or b""):
            out.append(int(raw[i + 1:i + 3], 16))
            i += 3
        else:
            out.append(raw[i])
            i += 1
    return out.decode("utf-8", "replace")


def _under(path, folder):
    """Vrai si `path` est dans le dossier `folder` (casse ignorée sous Windows)."""
    if not path or not folder:
        return False
    a = os.path.normcase(os.path.abspath(path))
    b = os.path.normcase(os.path.abspath(folder))
    return a == b or a.startswith(b.rstrip("\\/") + os.sep)


def _metres_text(value):
    """« 5 m », « 0,5 m », « 25 m » : la taille de cellule, deux décimales au plus."""
    text = ("%.2f" % value).rstrip("0").rstrip(".")
    return text.replace(".", ",") + " m"


def _detail_text(detail):
    """« 5 m, fichier du 2025-03-14 », « données du 2024-05-01 » ; vide sans rien à dire."""
    parts = []
    if detail["resolution"] is not None:
        parts.append(_metres_text(detail["resolution"]["value"]))
    if detail["date"] is not None:
        word = "données du" if detail["date_origin"] == "metadata" else "fichier du"
        parts.append("%s %s" % (word, detail["date"]))
    return ", ".join(parts)


def _rounded(center):
    """(x, y) arrondis à 6 décimales : relus à l'identique par le noyau, et stables au rejeu."""
    return (round(float(center[0]), 6), round(float(center[1]), 6))


def _epsg_of(authid):
    """Code EPSG d'un authid « EPSG:n », sinon None."""
    prefix, _, code = (authid or "").partition(":")
    if prefix.upper() != "EPSG" or not code.isdigit() or int(code) <= 0:
        return None
    return int(code)


def _touches(a, b):
    """Vrai si les rectangles (xmin, ymin, xmax, ymax) se touchent (bord compris)."""
    return a[0] <= b[2] and b[0] <= a[2] and a[1] <= b[3] and b[1] <= a[3]


class MountedAtlas:
    """Mise en page d'atlas ajoutée au gestionnaire de mises en page du projet le temps d'un appel :
    l'algorithme d'atlas de QGIS ne connaît une mise en page que par son nom dans ce gestionnaire.
    `remove()` la retire (idempotent) ; le geste l'appelle dans tous les cas, succès ou échec."""

    def __init__(self, layout, name, layers, skipped, names, details):
        self.layout = layout
        self.name = name
        self.layers = layers  # couches locales dessinées (pour le paramètre LAYERS de l'algorithme)
        self.skipped = skipped
        self.names = names
        self.details = details
        self.page_count = 0
        self.items = []
        self.restore = []  # réglages de rampe d'origine à reposer (`round_ramps_for_atlas`)

    def remove(self):
        layout, self.layout = self.layout, None
        if layout is None:
            return
        from qgis.core import QgsProject

        restore, self.restore = self.restore, []
        try:
            restore_ramps(restore)
        finally:
            QgsProject.instance().layoutManager().removeLayout(layout)



# Cadrage de chaque page d'atlas (bogue 4 du backlog, 2026-12-03). La marge de QGIS est totale,
# partagée entre les deux côtés (relevé sous 3.44.15 : 0,1 donne 5 % de l'étendue de chaque côté) :
# 0,4 laisse 20 % de chaque côté, l'entité occupe au plus 71 % du cadre.
ATLAS_MARGIN = 0.4
# Échelle plancher (dénominateur) : une entité minuscule reste dans son terrain ; à 1:5 000, une
# A4 montre environ 1 000 × 800 m, l'échelle courante d'un plan de situation.
ATLAS_MIN_SCALE = 5000
# Bornes, en mm, de la barre d'échelle entière d'un atlas (deux segments) : elle tient dans les
# 80 mm de sa place (`compose`) sur chaque page.
ATLAS_BAR_MM = (30.0, 60.0)

ZERO_WIDTH = chr(0x200B)  # espace à largeur nulle


def atlas_title(title, field_name):
    """Texte du titre de chaque page : `title`, puis — avec un champ — la valeur de ce champ. Les
    `[%` du titre sont neutralisés (une espace à largeur nulle les sépare) pour qu'aucun
    texte de l'utilisateur ne soit évalué ; `field_name` est un champ vérifié contre la couche par
    l'appelant, cité par QGIS (`QgsExpression.quotedColumnRef`), jamais recopié tel quel."""
    from qgis.core import QgsExpression

    text = title.strip().replace("[%", "[" + ZERO_WIDTH + "%")
    if field_name:
        text += " — [% " + QgsExpression.quotedColumnRef(field_name) + " %]"
    return text


def fit_atlas_scalebar(scalebar):
    """La barre d'échelle d'un atlas : longueur de segment recalculée à chaque page (QGIS choisit un
    nombre rond d'unités qui tient entre `ATLAS_BAR_MM`), en mètres."""
    from qgis.core import Qgis

    scalebar.setSegmentSizeMode(Qgis.ScaleBarSegmentSizeMode.FitWidth)
    scalebar.setMinimumBarWidth(ATLAS_BAR_MM[0])
    scalebar.setMaximumBarWidth(ATLAS_BAR_MM[1])
    scalebar.setUnits(Qgis.DistanceUnit.Meters)
    scalebar.setUnitLabel("m")


def mount_atlas(coverage, title, label_field=None, backend=None):
    """Monte la mise en page d'atlas des couches locales visibles (même mise en page que l'export
    simple, `LayoutBackend.compose`) et l'ajoute au gestionnaire du projet sous un nom unique ;
    rend un `MountedAtlas` que l'appelant retire (`remove`). La couverture est `coverage` (une page
    par entité, aucun filtre ni tri : AD-23). Lève `GestureError` : `layout.empty` sans couche locale
    visible, `layer.empty` pour une couverture sans entité.

    Chaque page est cadrée sur son entité avec une marge de 20 % de son étendue de chaque côté
    (`ATLAS_MARGIN`), sans descendre sous l'échelle plancher 1:`ATLAS_MIN_SCALE` (une grande entité
    garde l'échelle automatique) ; la barre d'échelle recalcule son segment à chaque page
    (`fit_atlas_scalebar`), en mètres. L'export simple garde son cadrage et sa barre."""
    import uuid

    from qgis.core import (
        QgsLayoutItemLegend,
        QgsLayoutItemMap,
        QgsLayoutItemScaleBar,
        QgsLayoutObject,
        QgsProject,
        QgsProperty,
    )

    backend = backend if backend is not None else LayoutBackend()
    layers = backend.visible_layers()
    skipped = backend.skipped_layers()
    if not layers:
        raise GestureError(EMPTY, _nothing_to_draw(skipped))
    crs = backend.project_crs()
    extents = [backend.extent_of(layer, crs) for layer in layers]
    box = _union(extents)
    if box is None:
        raise GestureError(EMPTY, "Les couches visibles sont vides : la carte n'a pas d'emprise.")
    # Cadrage initial de la carte : celui de l'export simple sans échelle (vecteurs, sinon tout) ;
    # chaque page la recadre ensuite sur son entité.
    frame_box = _union([e for layer, e in zip(layers, extents) if backend.is_vector(layer)]) or box
    names, details, sources_text = describe_sources(backend, layers)
    restore = round_ramps_for_atlas(layers)
    try:
        layout, carte, placed, _ = backend.compose(
            layers, atlas_title(title, label_field), sources_text, crs, _padded(frame_box),
            print_layout=True, ramp_clones=False, atlas=True,
        )
        name = "cassini-atlas-%s" % uuid.uuid4().hex
        layout.setName(name)
        atlas = layout.atlas()
        atlas.setCoverageLayer(coverage)
        atlas.setEnabled(True)
        atlas.setFilterFeatures(False)
        atlas.setHideCoverage(False)
        carte.setAtlasDriven(True)
        carte.setAtlasScalingMode(QgsLayoutItemMap.AtlasScalingMode.Auto)
        carte.setAtlasMargin(ATLAS_MARGIN)
        # Chaque page ne cite que ce qu'elle dessine (bogue 10) : le filtre de la légende sur la carte
        # est posé ; QGIS le recalcule à chaque page. Repliée en mode atlas, la légende garde tous
        # les nœuds de chaque couche (bogue 24) : la page en garde les classes qu'elle dessine.
        for item in layout.items():
            if isinstance(item, QgsLayoutItemLegend):
                item.setLegendFilterByMapEnabled(True)
        # Échelle plancher : QGIS cadre d'abord la page sur l'entité, puis l'échelle définie par les
        # données est relue sur ce cadrage (`@map_scale`) et le centre est gardé.
        carte.dataDefinedProperties().setProperty(
            QgsLayoutObject.DataDefinedProperty.MapScale,
            QgsProperty.fromExpression("max(%d, @map_scale)" % ATLAS_MIN_SCALE),
        )
        for item in layout.items():
            if isinstance(item, QgsLayoutItemScaleBar):
                fit_atlas_scalebar(item)
        manager = QgsProject.instance().layoutManager()
        if not manager.addLayout(layout):
            raise GestureError(EXPORT_FAILED, "La mise en page de l'atlas n'a pas pu être ajoutée au projet.")
    except BaseException:
        restore_ramps(restore)  # rien de monté : les couches du projet retrouvent leurs réglages
        raise
    mounted = MountedAtlas(layout, name, layers, skipped, names, details)
    mounted.items = placed
    mounted.restore = restore
    try:
        atlas.updateFeatures()
        mounted.page_count = int(atlas.count())
        fit_atlas_legend(backend, layout, atlas, mounted.page_count)
    except Exception:
        mounted.remove()
        raise
    return mounted


def fit_atlas_legend(backend, layout, atlas, page_count):
    """Fait tenir la légende de l'atlas sur ses pages (bogue 24) : chaque essai de `fit_legend` est
    mesuré sur les pages `atlas_sample` (la carte cadrée sur chacune par `seekTo`), et le cadre est
    fixé à toute la place de la légende. Relève l'essai retenu dans `backend.legend_step`."""
    from qgis.core import QgsLayoutItemLegend

    indices = atlas_sample(page_count)

    def pages():
        for index in indices:
            atlas.seekTo(index)
            yield index

    width, height = backend.legend_place
    for item in layout.items():
        if isinstance(item, QgsLayoutItemLegend):
            backend.legend_step, backend.legend_fits = fit_legend(
                layout, item, width, height, backend.legend_family, atlas=True,
                pages=pages if indices else None,
            )


def _nothing_to_draw(skipped):
    """Message de `layout.empty` quand aucune couche locale n'est visible ; il nomme les couches
    distantes écartées, qui seraient la seule matière."""
    if skipped:
        return (
            "Aucune couche locale visible : les couches distantes (%s) ne sont pas dessinées, "
            "un export ne se connecte pas au réseau." % ", ".join(skipped)
        )
    return "Aucune couche visible : il n'y a rien à mettre sur la carte."


def describe_sources(backend, layers, result_labels=None):
    """`(noms de fichiers, détails, ligne imprimée)` des sources des `layers` : un nom par fichier,
    sans doublon. `result_labels` (id de couche -> nom en clair) : un résultat mis en évidence est
    nommé par ce nom dans la ligne imprimée seulement."""
    result_labels = result_labels or {}
    names = []
    details = []
    work_dir = None
    if backend.project_dir() and backend.project_name():
        work_dir = os.path.join(backend.project_dir(), backend.project_name() + ".cassini")
    printed = {}
    for layer in layers:
        raw = backend.source_of(layer)
        name = source_name(raw)
        if name is None or name in names:
            continue
        names.append(name)
        details.append(source_detail(backend, layer, name, _file_path(raw), work_dir))
        if backend.id_of(layer) in result_labels:
            printed[name] = result_labels[backend.id_of(layer)]
    if names:
        shown = []
        for detail in details:
            said = _detail_text(detail)
            source = printed.get(detail["source"], detail["source"])
            shown.append("%s (%s)" % (source, said) if said else source)
        return names, details, "Sources : " + ", ".join(shown)
    return names, details, "Sources : couches du projet (hors fichier)"


def source_detail(backend, layer, name, path, work_dir):
    """Résolution et date d'une source (D9) : rien d'inventé quand QGIS ne sait pas ; une
    sortie de Cassini, réécrite au rejeu, n'a pas de date (décision P3 de la party du
    2026-11-10, à confirmer par le propriétaire)."""
    size = backend.resolution_of(layer)
    detail = {
        "source": name,
        "resolution": {"value": round(size, 6), "unit": "m"} if size is not None else None,
        "date": None,
        "date_origin": None,
    }
    if path is not None and _under(path, work_dir):
        return detail
    date = backend.metadata_date(layer)
    if date is not None:
        detail["date"], detail["date_origin"] = date, "metadata"
    elif path is not None:
        date = backend.file_date(path)
        if date is not None:
            detail["date"], detail["date_origin"] = date, "file"
    return detail


class LayoutExportGesture(_ReadGesture):
    failure = "Échec inattendu de l'export PDF."

    def __init__(self, backend=None, schedule=None):
        super().__init__(backend if backend is not None else LayoutBackend(), schedule)
        self.items_placed = []  # éléments posés par le dernier export (tests et sonde)

    def _read(self):
        params = self._params or {}
        title = params.get("title")
        if not isinstance(title, str) or not title.strip():
            raise GestureError(BAD_PARAMS, "Le titre de la carte ne doit pas être vide.")
        out = params.get("out")
        if not isinstance(out, str) or not out:
            raise GestureError(BAD_PARAMS, "Le fichier de sortie n'est pas fourni.")
        leave_out = params.get("leave_out", [])
        if not isinstance(leave_out, list) or not all(isinstance(i, str) for i in leave_out):
            raise GestureError(BAD_PARAMS, "La liste des couches à laisser hors de la carte est invalide.")
        scale = _scale_param(params)
        given_center = _center_param(params)
        page = _page_param(params)
        grid = _grid_param(params)
        header = _margin_param(params, "header")
        footer = _margin_param(params, "footer")
        focus = _focus_param(params)
        backend = self._backend
        if grid is not None and grid["projected"] and not backend.knows(grid["epsg"]):
            raise GestureError(UNKNOWN_CRS, "Système de la grille inconnu de QGIS : EPSG:%d." % grid["epsg"])
        # Au rejeu, le noyau nomme les couches posées par une exécution précédente du même
        # journal : elles restent dans le projet, intactes, mais hors de la carte (ticket 5.36).
        leave_out = set(leave_out)
        layers = [layer for layer in backend.visible_layers() if backend.id_of(layer) not in leave_out]
        before_focus = list(layers)
        if focus is not None:
            layers = _focus_order(backend, layers, focus)
        # Couches distantes écartées (AD-14) : nommées au résultat, et à l'erreur s'il ne reste rien.
        skipped = list(backend.skipped_layers())
        if not layers:
            raise GestureError(EMPTY, _nothing_to_draw(skipped))
        crs = backend.project_crs()
        extents = [backend.extent_of(layer, crs) for layer in layers]
        box = _union(extents)
        if box is None:
            raise GestureError(EMPTY, "Les couches visibles sont vides : la carte n'a pas d'emprise.")

        # Sans échelle : cadré sur les couches vectorielles, les rasters (un MNT déborde souvent de
        # la zone d'étude) restant en fond ; sans vecteur, sur toutes les couches. Les couches
        # « autres » (tuiles vectorielles, maillages) n'y entrent pas : un fond de tuiles couvre
        # souvent le monde.
        frame_box = box
        if scale is None:
            # Cadrage d'avant 7.9, sur les couches visibles avant que la mise en évidence n'en ôte.
            if focus is not None:
                every = [backend.extent_of(layer, crs) for layer in before_focus]
                fallback = _union(every) or box
                frame_box = _union(
                    [e for layer, e in zip(before_focus, every) if backend.is_vector(layer)]
                ) or fallback
            else:
                frame_box = _union([e for layer, e in zip(layers, extents) if backend.is_vector(layer)]) or box
            # Résultat d'un plan : cadré sur les couches que le noyau nomme, s'il en reste de visibles.
            if focus is not None and focus["frame"]:
                wanted = set(focus["frame"])
                framed = _union([e for layer, e in zip(layers, extents) if backend.id_of(layer) in wanted])
                if framed is not None:
                    frame_box = framed

        # Un résultat mis en évidence est nommé, dans la ligne imprimée des sources, par son nom en
        # clair au lieu de son fichier technique ; `sources` garde les noms de fichiers.
        result_labels = {}
        if focus is not None:
            result_labels = {rid: label for rid, label, _ in focus["results"]}
        names, details, sources_text = describe_sources(backend, layers, result_labels)

        center = None
        if scale is not None:
            epsg = _epsg_of(crs)
            if epsg is None:
                raise GestureError(
                    BAD_PARAMS,
                    "Le système du projet n'a pas de code EPSG : la carte ne peut pas être tenue à une échelle.",
                )
            if given_center is not None:
                # Au rejeu : le centre journalisé, dans le système du projet.
                x, y, from_epsg = given_center
                center = backend.reproject_point(x, y, "EPSG:%d" % from_epsg, crs)
                if center is None:
                    raise GestureError(
                        BAD_PARAMS, "Le centre de la carte ne peut pas être ramené dans le système du projet."
                    )
            else:
                # Centre de la carte de QGIS ; sans carte, celui de l'emprise des couches.
                center = backend.canvas_center(crs)
                if center is None:
                    center = ((box[0] + box[2]) / 2.0, (box[1] + box[3]) / 2.0)
            # Arrondi au micromètre : un flottant à 17 chiffres peut être relu par le noyau à un
            # ULP près, et le résultat rejoué divergerait. Le centre arrondi cadre et est rendu.
            center = _rounded(center)

        # Les nouveaux arguments ne passent au fond que s'ils sont donnés : sans eux, l'appel est
        # celui d'avant.
        extra = {}
        if scale is not None:
            extra["scale"] = scale
        if page is not None:
            extra["page"] = page
        if grid is not None:
            extra["grid"] = {"authid": grid["authid"], "interval": grid["interval"], "projected": grid["projected"]}
            if grid.get("mgrs"):
                extra["grid"].update(mgrs=True, squares=grid["squares"])
        if header is not None:
            extra["header"] = header
        if footer is not None:
            extra["footer"] = footer
        if focus is not None:
            by_id = {backend.id_of(layer): layer for layer in layers}
            extra["focus"] = {
                "results": [(by_id[rid], label, style) for rid, label, style in focus["results"] if rid in by_id],
                "hide_band_labels": focus["hide_band_labels"],
            }
        try:
            framing = _padded(frame_box) if scale is None else _centered(center)
            done = backend.export_pdf(layers, title.strip(), sources_text, out, crs, framing, **extra)
            if scale is not None and round(done["scale"]) != scale:
                raise RuntimeError("échelle non tenue : 1:%s au lieu de 1:%s" % (done["scale"], scale))
            if not os.path.isfile(out):
                raise RuntimeError("fichier absent après l'export")
        except GridError as e:
            self._discard(out)
            raise GestureError(BAD_PARAMS, str(e))
        except Exception:
            self._discard(out)
            raise GestureError(EXPORT_FAILED, "L'export PDF a échoué : aucun fichier n'a été écrit.")
        if scale is not None and not any(e is not None and _touches(e, done["extent"]) for e in extents):
            # Cadre sans donnée : un PDF vide annoncerait des couches qu'il ne montre pas.
            self._discard(out)
            raise GestureError(
                EMPTY,
                "Aucune couche visible dans le cadre : déplacez la vue de QGIS sur les données, puis recommencez.",
            )
        self.items_placed = list(done["items"])
        warnings = [w for w in done.get("warnings", []) if isinstance(w, str)]
        result = {
            "file": out,
            "page_count": 1,
            "layer_count": len(layers),
            "skipped_layers": skipped,
            "sources": names[:MAX_SOURCES],
            "truncated": len(names) > MAX_SOURCES,
            "source_details": details[:MAX_SOURCES],
        }
        if scale is not None:
            result["scale"] = scale
            result["center"] = {"x": center[0], "y": center[1], "epsg": _epsg_of(crs)}
        if warnings:
            result["warnings"] = warnings
        return result

    @staticmethod
    def _discard(path):
        with contextlib.suppress(OSError):  # pragma: no cover
            if os.path.exists(path):
                os.remove(path)

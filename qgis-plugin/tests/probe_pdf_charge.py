r"""Sonde manuelle sous le vrai QGIS : les PDF d'un projet chargé et réaliste, rendus en images à
regarder (ticket 6 du backlog, qui garde ensemble les bogues 1 à 5).

À lancer avec le Python de QGIS (pas par `unittest` : le nom ne commence pas par `test`), sous
`QT_QPA_PLATFORM=windows` pour que le PDF porte les vraies polices (hors écran, le texte sort en
pavés noirs) :

    "C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat" qgis-plugin/tests/probe_pdf_charge.py [dossier]

Aucun noyau ni aucune donnée hors dépôt : tout est écrit dans `dossier` (sinon un dossier
temporaire). Le projet, en UTM 31N (EPSG:32631), couvre 60 × 60 km et compte 26 couches, chacune
dans son fichier : une image RVB, un MNT et son ombrage (GeoTIFF), six surfaces catégorisées de
30 classes, quatre surfaces simples, un réseau dense (routes, chemins, voie ferrée, rivières), des
points étiquetés, un tableau sans géométrie, un GeoPackage de limites couvrant toute l'emprise
ouvert par le vrai geste `layer.add`, puis — comme après des plans — trois sorties encore sous
leur nom de fichier (« 100-analysis.dissolve »), posées en tête avec le symbole plein de QGIS comme
dans un projet d'avant le bogue 7, une sortie 105 déjà éclaircie et une couverture de petits sites ;
enfin le décompte des
villages par commune, produit par le vrai geste `analysis.count_points_in_polygon`, et un GeoJSON
de polygones écrit comme par le noyau, ouvert par le vrai geste `layer.open_vector` ; ces deux-là
reçoivent le nom lisible que le noyau compose (champ caché `layer_name`, bogue 12). Un GeoTIFF de
secteur est ouvert par le vrai geste `layer.add` après les vecteurs (bogue 23).

Exports par les vrais gestes, chacun relevé juste avant (légende, grilles) et juste après
(places des éléments) l'écriture du PDF :

    a3-paysage, a4-portrait, utm-1-km, utm-10-km, graticule-0-01, mgrs-10-km-a3 (A3 paysage,
    carroyage MGRS de 10 km), a3-deplie (A3 paysage, légende qui tient sans repli), atlas (pages
    relevées par `mount_atlas`, PDF écrit par `layout.export_atlas`).

Chaque contrôle porte le numéro du bogue qu'il garde :

- [bogue 1] légende : chaque couche dessinée y a au moins un symbole (sauf une image RVB repliée,
  bogue 10) ; aucun tableau ; aucun nom
  de fichier de sortie, chacune nommée « Résultat de l'étape N » ;
- [bogue 2] carroyage serré (UTM 1 km, graticule 0,01°) : la grille étiquetée laisse au moins
  `MIN_LABEL_GAP_MM` entre deux étiquettes sur la page, et des lignes à moins de 5 mm sont en
  trait plus fin que celui d'une grille neuve ; carroyage raisonnable (10 km) : une grille
  étiquetée, trait par défaut, aucun avertissement ;
- [bogue 3] la couche ajoutée par `layer.add` n'est au-dessus d'aucune couche de points ou de
  lignes, et son remplissage laisse voir la carte ;
- [bogue 4] chaque page d'atlas : marge d'au moins 10 % de l'entité de chaque côté, entité sur au
  plus 75 % du cadre, barre d'échelle de 20 à 80 mm aux graduations distinctes ; le geste écrit
  un PDF d'une page par site ;
- [bogue 5] A4 portrait : les données couvrent au moins 45 % de la page, légende et barre sous la
  carte, rien hors de la page ni chevauché, légende au-dessus des sources ;
- [bogue 7] de même pour les résultats de polygones d'un plan précédent (décompte des villages
  par commune, GeoJSON du noyau), que l'export suivant ne met pas en évidence, malgré les
  sorties opaques déjà posées au-dessus des points ;
- [bogue 8] chaque export simple porte sa barre d'échelle : entière sur la page, graduations
  chiffrées et distinctes, sans chevaucher la carte, la légende, les textes (sources, encart des
  carrés MGRS) ni la bande des étiquettes du carroyage sous la carte ;
- [bogue 9] la ligne des sources de chaque export et de l'atlas tient dans son cadre (texte
  renvoyé à la ligne comme QGIS le dessine), cadre entier sur la page ;
- [bogue 10] légende repliée : l'image RVB sans carré d'une seule bande, les bornes de la rampe
  du MNT arrondies (deux décimales au plus pour son écart de 1 355 m) ; chaque page d'atlas ne cite que les couches qu'elle
  dessine (un objet dans le cadre de la page pour une couche vecteur) ;
- [bogue 12] le décompte et le GeoJSON posés par les vrais gestes portent le nom que le noyau
  leur donne, que la légende garde ; leur résultat garde le radical du fichier ;
- [bogue 23] le GeoTIFF ouvert par `layer.add` se range juste au-dessus du premier raster de
  l'arbre, sous tous les vecteurs ; à l'export « a3-paysage », les trois sorties opaques d'avant
  (100 à 102) sont dessinées sur la carte de la mise en page par un clone éclairci, rangé juste
  sous la plus basse couche de points ou de lignes, et le décompte déjà éclairci par la couche
  elle-même ; dans le projet, après tous les exports, ces couches gardent leur symbole plein et
  l'arbre son ordre ;
- [bogue 15] aucune légende (exports sans `focus`, pages d'atlas) n'écrit l'intitulé de bande de
  QGIS (« Band 1 (Gray) ») sous un raster ; l'export « a3-deplie » (occupations masquées le temps
  de l'export) garde une légende dépliée, où le MNT et l'ombrage ont leur rampe.

Chaque PDF est rendu en PNG à côté (GDAL, 60 dpi, une image par page) : les regarder fait partie
de la vérification (CLAUDE.md §8, « PDF vérifié »). Termine par `RÉSULTAT : OK` ou
`RÉSULTAT : ÉCHEC`, avec la liste des bogues en échec.
"""

import array
import json
import math
import os
import random
import re
import sys
import tempfile
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "qgis-plugin", "cassini_qgis"))

from osgeo import gdal, osr  # noqa: E402

gdal.UseExceptions()
from qgis.analysis import QgsNativeAlgorithms  # noqa: E402
from qgis.core import (  # noqa: E402
    Qgis,
    QgsApplication,
    QgsCategorizedSymbolRenderer,
    QgsColorRampLegendNode,
    QgsCoordinateReferenceSystem,
    QgsCoordinateTransform,
    QgsCoordinateTransformContext,
    QgsFeature,
    QgsFeatureRequest,
    QgsFillSymbol,
    QgsGeometry,
    QgsLayout,
    QgsLayoutExporter,
    QgsLayoutItemLabel,
    QgsLayoutItemLegend,
    QgsLayoutItemMap,
    QgsLayoutItemMapGrid,
    QgsLayoutItemPicture,
    QgsLayoutItemScaleBar,
    QgsLayoutUtils,
    QgsLineSymbol,
    QgsMarkerSymbol,
    QgsNumericFormatContext,
    QgsPalLayerSettings,
    QgsProject,
    QgsRasterLayer,
    QgsRectangle,
    QgsRendererCategory,
    QgsSimpleLegendNode,
    QgsSingleSymbolRenderer,
    QgsSymbol,
    QgsTextRenderer,
    QgsUnitTypes,
    QgsVectorFileWriter,
    QgsVectorLayer,
    QgsVectorLayerSimpleLabeling,
    QgsWkbTypes,
)
from qgis.PyQt.QtCore import QCoreApplication, QLocale, Qt, QTimer  # noqa: E402

app = QgsApplication([], False)
QgsApplication.initQgis()
QgsApplication.processingRegistry().addProvider(QgsNativeAlgorithms())
import analysis  # noqa: E402
import layer_add  # noqa: E402
import layout_export  # noqa: E402
import vector_output  # noqa: E402

EPSG = 32631
X0, Y0, SPAN = 480000, 4800000, 60000  # emprise du projet : 60 × 60 km en UTM 31N
DATA = (X0, Y0, X0 + SPAN, Y0 + SPAN)
# Noms lisibles que le noyau compose et passe aux gestes qui posent une couche (bogue 12).
COUNT_NAME = "Nombre de villages par limites (étape 103)"
GEOJSON_NAME = "Champ de vision, rayon 12 km (étape 104)"
TECHNICAL = re.compile(r"^\d+-[a-z][a-z0-9_]*\.[a-z0-9_.]+")
# Intitulé de bande que QGIS pose sous un raster (« Band 1 (Gray) ») : jamais dans la légende (bogue 15).
BAND_LABEL = re.compile(r"^Bande? \d+ ?[(:]")  # « Band 1 (Gray) », « Band 1: altitude (Gray) »
# Écart minimal, sur la page, entre deux étiquettes d'une même grille : seuil de séparation relevé
# sous QGIS 3.44.15 sur ce projet (2026-12-03) — l'ancien code étiquette tous les 1,9 à 2,7 mm, le
# code corrigé tous les 9,5 à 13 mm ; 6 mm sépare franchement les deux.
MIN_LABEL_GAP_MM = 6.0
DENSE_LINES_MM = 5.0  # sous cet écart entre lignes, le trait doit être allégé

out_dir = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="cassini-pdf-charge-")
data_dir = os.path.join(out_dir, "donnees")
os.makedirs(data_dir, exist_ok=True)
project = QgsProject.instance()
checks = []  # (bogue, libellé, réussi)
captures = []  # relevé de chaque mise en page exportée
pdfs = []  # PDF écrits, rendus en PNG à la fin
keep = []  # gestes tenus en vie jusqu'à leur réponse
state = {}


def check(bug, label, condition, detail=""):
    checks.append((bug, label, bool(condition)))
    print(("ok     " if condition else "ECHEC  ") + "[bogue %d] %s" % (bug, label)
          + (" : %s" % (detail,) if detail and not condition else ""))


# -- relevé des mises en page, par un espion sur l'export -----------------------------------------
def _rect(item):
    pos, size = item.positionWithUnits(), item.sizeWithUnits()
    return (pos.x(), pos.y(), size.width(), size.height())


def is_rgb(layer):
    return isinstance(layer, QgsRasterLayer) and layer.renderer() is not None and (
        layer.renderer().type() == "multibandcolor")


def ramp_bounds(layer):
    """Bornes de la rampe d'un raster gris ou pseudo-couleur, lues sur son rendu."""
    renderer = layer.renderer() if isinstance(layer, QgsRasterLayer) else None
    if renderer is None:
        return None
    if renderer.type() == "singlebandgray" and renderer.contrastEnhancement() is not None:
        return renderer.contrastEnhancement().minimumValue(), renderer.contrastEnhancement().maximumValue()
    if renderer.type() == "singlebandpseudocolor":
        return renderer.classificationMin(), renderer.classificationMax()
    return None


def fill_alpha(layer):
    """Opacité effective (0-255) du remplissage d'une couche vecteur à symbole unique, None sinon."""
    if not isinstance(layer, QgsVectorLayer) or not isinstance(layer.renderer(), QgsSingleSymbolRenderer):
        return None
    symbol = layer.renderer().symbol()
    fill = symbol.symbolLayer(0) if symbol is not None and symbol.symbolLayerCount() else None
    if fill is None or not hasattr(fill, "fillColor"):
        return None
    return fill.fillColor().alpha() * symbol.opacity() * layer.opacity()


def page_entry(layer):
    """Couche de la carte d'une mise en page : (id, nom, genre, opacité du remplissage)."""
    kind = "raster" if isinstance(layer, QgsRasterLayer) else (
        {Qgis.GeometryType.Point: "point", Qgis.GeometryType.Line: "line",
         Qgis.GeometryType.Polygon: "polygon"}.get(layer.geometryType(), "none")
        if isinstance(layer, QgsVectorLayer) else "other")
    return (layer.id(), layer.name(), kind, fill_alpha(layer))


def _legend_rows(legend):
    model = legend.model()
    rows = []
    for node in model.rootGroup().findLayers():
        shown = model.layerLegendNodes(node)
        ramps = []
        for n in shown:
            bounds = ramp_bounds(node.layer()) if isinstance(
                n, QgsColorRampLegendNode) else None
            if bounds is not None:
                settings = n.settings()  # tenu : le format appartient à ces réglages
                ramps += [settings.numericFormat().formatDouble(v, QgsNumericFormatContext()) for v in bounds]
        rows.append({
            "layer": node.layer(),
            "name": node.name(),
            "symbols": len([n for n in shown if not isinstance(n, QgsSimpleLegendNode)]),
            "texts": [str(n.data(Qt.ItemDataRole.DisplayRole) or "") for n in shown],
            "ramps": ramps,
        })
    return rows


def _grid_rows(carte):
    rows = []
    for g in carte.grids().asList():
        rows.append({
            "interval": (g.intervalX(), g.intervalY()),
            "lines": g.style() != QgsLayoutItemMapGrid.GridStyle.FrameAnnotationsOnly,
            "labels": g.annotationEnabled(),
            "width": g.lineSymbol().width() if g.lineSymbol() else None,
            "crs": g.crs() if g.crs().isValid() else carte.crs(),
            "extent": carte.extent(),
            "frame": _rect(carte),
            "map_crs": carte.crs() if carte.crs().isValid() else project.crs(),
            # Bande des étiquettes sous le cadre : écart au cadre plus hauteur des chiffres, prise
            # aux trois quarts du corps (pt -> mm), comme QGIS les place.
            "label_band": (g.annotationFrameDistance() + 0.75 * g.annotationTextFormat().size() * 25.4 / 72
                           if g.annotationEnabled() else 0.0),
        })
    return rows


def needed_height(layout, item):
    """Hauteur (mm) que demande le texte de l'étiquette, au plus large de deux comptes de lignes :
    le moteur de texte de QGIS à 300 dpi (à la résolution de l'écran, l'arrondi des petites polices
    fait compter une ligne de moins que le PDF n'en a), et une coupure aux espaces mesurée par
    `QgsLayoutUtils.textWidthMM` sur toute la largeur (le moteur seul a compté une ligne de moins
    que le PDF A4 paysage)."""
    context = QgsLayoutUtils.createRenderContextForLayout(layout, None, 300)
    k = context.scaleFactor()
    fmt = item.textFormat()
    width = _rect(item)[2] - 2 * item.marginX()
    font = fmt.toQFont()
    font.setPointSizeF(fmt.size())
    lines, current = 1, ""
    for word in item.text().split(" "):
        candidate = word if not current else current + " " + word
        if current and QgsLayoutUtils.textWidthMM(font, candidate) > width:
            lines, current = lines + 1, word
        else:
            current = candidate
    count = max(lines, len(QgsTextRenderer.wrappedText(context, item.text(), width * k, fmt)))
    return QgsTextRenderer.textHeight(context, fmt, ["Hg"] * count, Qgis.TextLayoutMode.Rectangle) / k + 2 * item.marginY()


def check_sources(label, row):
    """Bogue 9 : la ligne des sources tient dans son cadre, cadre entier sur la page."""
    found = [(text, r) for text, r in row["labels"] if text.startswith("Sources")]
    if not found or "sources_need" not in row:
        check(9, "%s : ligne des sources posée" % label, False)
        return
    text, r = found[0]
    w, h = row["page"]
    need = row["sources_need"]
    check(9, "%s : sources dans leur cadre (%.1f mm pour %.1f mm), sur la page" % (label, need, r[3]),
          need <= r[3] + 0.2 and _bottom(r) <= h + 0.5 and r[0] + r[2] <= w + 0.5, text[-60:])


def _spy_export(self, *args, **kwargs):
    layout = self.layout()
    row = {"legend": None, "grids": [], "labels": [], "legend_step": state.pop("legend_step", None)}
    for item in layout.items():
        if isinstance(item, QgsLayoutItemLegend):
            row["legend_rows"] = _legend_rows(item)
        elif isinstance(item, QgsLayoutItemMap):
            row["grids"] += _grid_rows(item)
    result = _export_to_pdf(self, *args, **kwargs)
    # La légende est redimensionnée au dessin : les places se relèvent après l'export.
    size = layout.pageCollection().page(0).pageSize()
    row["page"] = (size.width(), size.height())
    for item in layout.items():
        if isinstance(item, QgsLayoutItemMap):
            if item.hasBackground():  # la carte des couches ; celle du carroyage n'a pas de fond
                row["map_layers"] = [page_entry(layer) for layer in item.layers()]
                e = item.extent()
                row["map"] = _rect(item)
                row["extent"] = (e.xMinimum(), e.yMinimum(), e.xMaximum(), e.yMaximum())
        elif isinstance(item, QgsLayoutItemLegend):
            row["legend"] = _rect(item)
        elif isinstance(item, QgsLayoutItemScaleBar):
            row["scalebar"] = _rect(item)
            row["bar_labels"] = bar_labels(item)
        elif isinstance(item, QgsLayoutItemPicture):
            row["arrow"] = _rect(item)
        elif isinstance(item, QgsLayoutItemLabel):
            row["labels"].append((item.text(), _rect(item)))
            if item.text().startswith("Sources"):
                row["sources_need"] = needed_height(layout, item)
    captures.append(row)
    return result


_export_to_pdf = QgsLayoutExporter.exportToPdf
QgsLayoutExporter.exportToPdf = _spy_export


def _spy_fit_legend(*args, **kwargs):
    """Relève l'essai de légende retenu (replié ou non) pour la capture de l'export qui suit."""
    result = _fit_legend(*args, **kwargs)
    state["legend_step"] = result[0]
    return result


_fit_legend = layout_export.fit_legend
layout_export.fit_legend = _spy_fit_legend


# -- données synthétiques ----------------------------------------------------------------------
def write_raster(name, bands, dtype, values_of):
    """GeoTIFF de 600 × 600 pixels de 100 m sur l'emprise ; `values_of(band)` rend les octets."""
    path = os.path.join(data_dir, name + ".tif")
    ds = gdal.GetDriverByName("GTiff").Create(path, 600, 600, bands, dtype)
    ds.SetGeoTransform((X0, 100, 0, Y0 + SPAN, 0, -100))
    srs = osr.SpatialReference()
    srs.ImportFromEPSG(EPSG)
    ds.SetProjection(srs.ExportToWkt())
    for b in range(bands):
        ds.GetRasterBand(b + 1).WriteRaster(0, 0, 600, 600, values_of(b))
    ds = None
    return path


def elevation(c, r):
    return 650 + 420 * math.sin(c / 37.0) * math.cos(r / 53.0) + 260 * math.sin((c + 2 * r) / 97.0)


def make_rasters():
    heights = array.array("f", [elevation(c, r) for r in range(600) for c in range(600)])
    dem = write_raster("mnt-25m", 1, gdal.GDT_Float32, lambda b: heights.tobytes())

    def rgb(b):
        out = bytearray()
        for r in range(600):
            for c in range(600):
                z = heights[r * 600 + c]
                v = (z - 200) / 1100.0
                base = (95 + 90 * v, 140 + 60 * math.sin(c / 19.0) * math.cos(r / 23.0), 80 + 40 * v)[b]
                out.append(max(0, min(255, int(base))))
        return bytes(out)

    image = write_raster("ortho-2024", 3, gdal.GDT_Byte, rgb)
    shade = os.path.join(data_dir, "ombrage.tif")
    gdal.DEMProcessing(shade, dem, "hillshade")
    return image, dem, shade


def write_vector(name, kind, rows, fields=()):
    """GeoPackage `name.gpkg` d'une couche `kind` (Point, LineString, Polygon, None) ; `rows` :
    (wkt ou None, attributs). Rend le chemin."""
    uri = kind + ("?crs=EPSG:%d" % EPSG if kind != "None" else "")
    for i, (field, ftype) in enumerate(fields):
        uri += ("&" if "?" in uri else "?") + "field=%s:%s" % (field, ftype)
    src = QgsVectorLayer(uri, name, "memory")
    features = []
    for wkt, attrs in rows:
        f = QgsFeature(src.fields())
        if wkt:
            f.setGeometry(QgsGeometry.fromWkt(wkt))
        f.setAttributes(list(attrs))
        features.append(f)
    src.dataProvider().addFeatures(features)
    path = os.path.join(data_dir, name + ".gpkg")
    options = QgsVectorFileWriter.SaveVectorOptions()
    options.driverName = "GPKG"
    options.layerName = name
    error = QgsVectorFileWriter.writeAsVectorFormatV3(src, path, QgsCoordinateTransformContext(), options)
    assert error[0] == QgsVectorFileWriter.NoError, error
    return path


def box(x, y, w, h):
    return "POLYGON((%d %d,%d %d,%d %d,%d %d,%d %d))" % (x, y, x + w, y, x + w, y + h, x, y + h, x, y)


def line(points):
    return "LINESTRING(%s)" % ",".join("%d %d" % p for p in points)


def open_vector(path, name):
    layer = QgsVectorLayer(path, name, "ogr")
    assert layer.isValid(), path
    project.addMapLayer(layer)
    return layer


def simple(layer, props):
    cls = {"Point": QgsMarkerSymbol, "Line": QgsLineSymbol, "Polygon": QgsFillSymbol}
    kind = QgsWkbTypes.geometryDisplayString(layer.geometryType())
    layer.setRenderer(QgsSingleSymbolRenderer(cls[kind].createSimple(props)))


def labelled(layer, field):
    settings = QgsPalLayerSettings()
    settings.fieldName = field
    settings.enabled = True
    layer.setLabeling(QgsVectorLayerSimpleLabeling(settings))
    layer.setLabelsEnabled(True)


SITES = (  # petites entités de la couverture d'atlas : (nom, x, y, largeur, hauteur) en mètres
    ("Parcelle 3 ha", 12000, 14000, 200, 150),
    ("Parcelle 7 ha", 31000, 42000, 300, 250),
    ("Bâti isolé", 47000, 21000, 40, 30),
    ("Massif boisé", 20000, 30000, 2500, 1500),
)


def build():
    """Projet chargé, du fond vers le haut ; rend la couche de limites ajoutée par `layer.add`."""
    project.clear()
    project.setCrs(QgsCoordinateReferenceSystem("EPSG:%d" % EPSG))
    rnd = random.Random(6)
    image, dem, shade = make_rasters()
    for path, name in ((image, "ortho-2024"), (dem, "mnt-25m"), (shade, "ombrage")):
        layer = QgsRasterLayer(path, name, "gdal")
        assert layer.isValid(), path
        if name == "ombrage":
            layer.setOpacity(0.45)
        project.addMapLayer(layer)
    for n in range(6):
        rows = [(box(X0 + 2000 + (k % 10) * 5600, Y0 + 2500 + n * 9500 + (k // 10) * 2600, 1300, 1300),
                 ["c%02d" % k]) for k in range(30)]
        layer = open_vector(write_vector("occupation-%d" % n, "Polygon", rows, [("v", "string")]),
                            "occupation %d" % n)
        layer.setRenderer(QgsCategorizedSymbolRenderer("v", [
            QgsRendererCategory("c%02d" % k, QgsSymbol.defaultSymbol(layer.geometryType()),
                                "Classe d'occupation du sol numéro %02d" % k)
            for k in range(30)
        ]))
    surfaces = {
        "forets": ([box(X0 + 3000 + 14000 * i, Y0 + 40000 + 3000 * (i % 2), 9000, 6000) for i in range(4)],
                   {"color": "60,130,60,150", "outline_color": "30,90,30,255"}),
        "lacs": ([box(X0 + 8000 + 17000 * i, Y0 + 20000 + 5000 * i, 2500, 1800) for i in range(3)],
                 {"color": "120,170,230,255", "outline_color": "40,90,170,255"}),
        "zones-humides": ([box(X0 + 15000 + 9000 * i, Y0 + 52000, 4000, 2500) for i in range(4)],
                          {"color": "150,200,190,170", "outline_color": "70,130,120,255"}),
        "bati": ([box(X0 + rnd.randint(1000, 58000), Y0 + rnd.randint(1000, 58000), 250, 200) for _ in range(120)],
                 {"color": "200,90,80,255", "outline_color": "120,40,30,255"}),
    }
    for name, (wkts, props) in surfaces.items():
        simple(open_vector(write_vector(name, "Polygon", [(w, []) for w in wkts]), name), props)
    networks = {
        "rivieres": ([line([(X0 + 0, Y0 + 9000 + 15000 * i)] + [
            (X0 + 4000 * k, Y0 + 9000 + 15000 * i + int(2500 * math.sin(k / 1.7 + i))) for k in range(1, 16)])
            for i in range(3)], {"line_color": "60,110,200,255", "line_width": "0.6"}),
        "voie-ferree": ([line([(X0, Y0 + 27000), (X0 + 30000, Y0 + 33000), (X0 + SPAN, Y0 + 36000)]),
                         line([(X0 + 30000, Y0 + 33000), (X0 + 38000, Y0 + SPAN)])],
                        {"line_color": "40,40,40,255", "line_width": "0.7", "line_style": "dash"}),
        "routes": ([line([(X0 + rnd.randint(0, SPAN), Y0 + rnd.randint(0, SPAN)) for _ in range(3)])
                    for _ in range(160)], {"line_color": "230,140,40,255", "line_width": "0.4"}),
        "chemins": ([line([(x, y), (x + rnd.randint(-2500, 2500), y + rnd.randint(-2500, 2500))])
                     for x, y in ((X0 + rnd.randint(2500, SPAN - 2500), Y0 + rnd.randint(2500, SPAN - 2500))
                                  for _ in range(260))],
                    {"line_color": "120,90,60,255", "line_width": "0.2"}),
    }
    for name, (wkts, props) in networks.items():
        simple(open_vector(write_vector(name, "LineString", [(w, []) for w in wkts]), name), props)
    villages = [("POINT(%d %d)" % (X0 + rnd.randint(2000, 58000), Y0 + rnd.randint(2000, 58000)), ["Village %d" % k])
                for k in range(40)]
    layer = open_vector(write_vector("villages", "Point", villages, [("nom", "string")]), "villages")
    simple(layer, {"color": "20,20,20,255", "size": "1.8"})
    labelled(layer, "nom")
    state["villages"] = layer
    sommets = [("POINT(%d %d)" % (X0 + 3700 * (k % 16) + 900, Y0 + 5300 * (k // 2 % 11) + 1500),
                ["%d m" % (900 + 37 * k)]) for k in range(15)]
    layer = open_vector(write_vector("sommets", "Point", sommets, [("alt", "string")]), "sommets")
    simple(layer, {"name": "triangle", "color": "110,60,20,255", "size": "2.2"})
    labelled(layer, "alt")
    ponts = [("POINT(%d %d)" % (X0 + rnd.randint(0, SPAN), Y0 + rnd.randint(0, SPAN)), []) for _ in range(20)]
    simple(open_vector(write_vector("ponts", "Point", ponts), "ponts"), {"name": "square", "color": "90,90,90,255"})
    open_vector(write_vector("comptages", "None", [(None, ["Pont %d" % k, 100.0 * k]) for k in range(8)],
                             [("nom", "string"), ("trafic", "double")]), "comptages")
    # Limites ouvertes par le vrai geste, après les données de l'utilisateur.
    limits_rows = [(box(X0 + 30000 * (k % 2), Y0 + 30000 * (k // 2), 30000, 30000), ["Commune %d" % k])
                   for k in range(4)]
    limits_path = write_vector("limites-communales", "Polygon", limits_rows, [("nom", "string")])
    calls = []
    gesture = layer_add.LayerAddGesture(schedule=lambda fn: fn())
    gesture.start({"path": limits_path}, lambda result=None, error=None: calls.append((result, error)))
    added = len(calls) == 1 and calls[0][1] is None
    check(3, "le geste layer.add ouvre les limites", added, calls)
    limits = project.mapLayer(calls[0][0]["layer_id"]) if added else None
    # Puis, comme après des plans : trois sorties sous leur nom de fichier, une quatrième déjà
    # éclaircie (bogue 23 : ni clonée ni déplacée), et une couverture de sites.
    for step, name, wkt in ((100, "100-analysis.dissolve", box(X0 + 36000, Y0 + 8000, 6000, 4000)),
                            (101, "101-analysis.buffer", box(X0 + 6000, Y0 + 47000, 3000, 3000)),
                            (102, "102-terrain.viewshed-visible", box(X0 + 44000, Y0 + 44000, 5000, 7000))):
        open_vector(write_vector(name, "Polygon", [(wkt, [])]), name)  # en tête, opaques : projet d'avant
    light = open_vector(write_vector(LIGHT_OUTPUT, "Polygon", [(box(X0 + 24000, Y0 + 50000, 4000, 3000), [])]),
                        LIGHT_OUTPUT)
    simple(light, {"color": "150,60,160,110", "outline_color": "110,30,120,255"})
    rows = [(box(X0 + x, Y0 + y, w, h), [nom]) for nom, x, y, w, h in SITES]
    sites = open_vector(write_vector("sites", "Polygon", rows, [("nom", "string")]), "sites")
    simple(sites, {"color": "255,220,0,120", "outline_color": "200,120,0,255", "outline_width": "0.6"})
    state["sites"] = sites
    add_sector_raster()
    return limits


def add_sector_raster():
    """Bogue 23 : un GeoTIFF de secteur (20 × 20 km, au sud-ouest) ouvert par le vrai geste
    `layer.add` après tous les vecteurs se range juste au-dessus du premier raster de l'arbre."""
    path = os.path.join(data_dir, "secteur-pente.tif")
    ds = gdal.GetDriverByName("GTiff").Create(path, 200, 200, 1, gdal.GDT_Float32)
    ds.SetGeoTransform((X0 + 2000, 100, 0, Y0 + 22000, 0, -100))
    srs = osr.SpatialReference()
    srs.ImportFromEPSG(EPSG)
    ds.SetProjection(srs.ExportToWkt())
    values = array.array("f", [abs(math.sin(c / 11.0) * math.cos(r / 17.0)) * 30 for r in range(200) for c in range(200)])
    ds.GetRasterBand(1).WriteRaster(0, 0, 200, 200, values.tobytes())
    ds = None
    first_raster = next(n.layer().name() for n in project.layerTreeRoot().findLayers()
                        if isinstance(n.layer(), QgsRasterLayer) and n.isVisible())
    calls = []
    gesture = layer_add.LayerAddGesture(schedule=lambda fn: fn())
    gesture.start({"raster": path}, lambda result=None, error=None: calls.append((result, error)))
    added = len(calls) == 1 and calls[0][1] is None
    check(23, "le geste layer.add ouvre le GeoTIFF de secteur", added, calls)
    if not added:
        return
    nodes = project.layerTreeRoot().findLayers()
    ids = [n.layerId() for n in nodes]
    index = ids.index(calls[0][0]["layer_id"])
    below = nodes[index + 1].layer().name() if index + 1 < len(nodes) else None
    vectors_below = [n.layer().name() for n in nodes[index + 1:] if isinstance(n.layer(), QgsVectorLayer)]
    check(23, "le GeoTIFF ajouté est juste au-dessus du premier raster (« %s »), sous les vecteurs" % first_raster,
          below == first_raster and not vectors_below and index > 0, (below, vectors_below, index))
    print("       GeoTIFF au rang %d sur %d, au-dessus de « %s »" % (index, len(nodes), below))


LIGHT_OUTPUT = "105-analysis.buffer"  # sortie déjà éclaircie, au-dessus des points
OPAQUE_OUTPUTS = ("100-analysis.dissolve", "101-analysis.buffer", "102-terrain.viewshed-visible")


def project_state():
    """Ordre de l'arbre et opacité du remplissage des sorties, dans le projet."""
    return ([n.layerId() for n in project.layerTreeRoot().findLayers()],
            {name: fill_alpha(project.mapLayersByName(name)[0]) for name in OPAQUE_OUTPUTS})


def check_soft_outputs(label, row):
    """Bogue 23 : sur la carte de la mise en page, les sorties opaques d'avant sont des clones
    éclaircis (alpha de `soft_fill`) juste sous la plus basse couche de points ou de lignes ; le
    décompte et la sortie 105, déjà éclaircis, sont les couches du projet, à leur place."""
    page = row.get("map_layers") or []
    lowest = max((i for i, entry in enumerate(page) if entry[2] in ("point", "line")), default=-1)
    faults, places = [], []
    for name in OPAQUE_OUTPUTS:
        found = [(i, entry) for i, entry in enumerate(page) if entry[1] == name]
        if not found:
            faults.append("absente : %s" % name)
            continue
        i, (lid, _name, _kind, alpha) = found[0]
        places.append(i)
        original = project.mapLayersByName(name)[0]
        if lid == original.id() or alpha != layer_add.SOFT_FILL_ALPHA:
            faults.append((name, i, lid == original.id(), alpha))
    # Les trois, dans leur ordre, juste sous la plus basse couche de points ou de lignes (la
    # surface suivante, le GeoJSON 104, n'est pas une sortie à déplacer).
    if sorted(places) != list(range(lowest + 1, lowest + 1 + len(OPAQUE_OUTPUTS))):
        faults.append(("places", places, lowest))
    # La sortie déjà éclaircie n'est ni clonée ni déplacée : `is_plain_fill` l'écarte.
    light = project.mapLayersByName(LIGHT_OUTPUT)[0]
    tree = [n.layerId() for n in project.layerTreeRoot().findLayers() if n.isVisible()]
    ids = [entry[0] for entry in page]
    if light.id() not in ids or ids.index(light.id()) != tree.index(light.id()) or ids.index(light.id()) > lowest:
        faults.append(("105 clonée ou déplacée", light.id() in ids))
    count = state.get("count")
    if count is not None and count.id() not in [entry[0] for entry in page]:
        faults.append("décompte cloné")
    check(23, "%s : sorties opaques d'avant éclaircies sous les points et les lignes, sur la page" % label,
          not faults, faults)
    print("       carte (haut → bas) : %s" % [(e[1], e[3]) for e in page][:16])


def check_project_untouched():
    order, alphas = project_state()
    check(23, "le projet garde l'ordre de son arbre et ses sorties pleines après les exports %s" % alphas,
          order == state["tree"][0] and alphas == state["tree"][1]
          and all(a == 255 for a in alphas.values()), (alphas, order == state["tree"][0]))


# -- contrôles ---------------------------------------------------------------------------------
def check_legend(label, rows):
    if rows is None:
        check(1, "%s : légende relevée" % label, False)
        return
    faults = []
    for row in rows:
        layer = row["layer"]
        if isinstance(layer, QgsVectorLayer) and not layer.isSpatial():
            faults.append("tableau %s" % layer.name())
            continue
        if row["symbols"] < 1 and not is_rgb(layer):
            faults.append("sans symbole : %s" % row["name"])
        for text in [row["name"]] + row["texts"]:
            if TECHNICAL.match(text):
                faults.append("nom technique : %s" % text)
        if TECHNICAL.match(layer.name()):
            wanted = "Résultat de l'étape %s" % layer.name().split("-", 1)[0]
            if wanted not in [row["name"]] + row["texts"]:
                faults.append("sortie mal nommée : %s" % row["name"])
        # Une sortie posée sous le nom du noyau garde ce nom à la légende (bogue 12).
        if layer.name() in (COUNT_NAME, GEOJSON_NAME) and layer.name() not in [row["name"]] + row["texts"]:
            faults.append("nom du noyau perdu : %s" % row["name"])
    # Par nom : un raster à rampe arrondie est dessiné par un clone (bogue 10), d'un autre id.
    shown = {row["layer"].name() for row in rows}
    missing = [project.mapLayer(i).name() for i in state["spatial"] if project.mapLayer(i).name() not in shown]
    if missing:
        faults.append("absentes de la légende : %s" % missing)
    check(1, "%s : légende, un symbole par couche, ni tableau ni nom de fichier de sortie (%d lignes)"
          % (label, len(rows)), not faults, faults[:8])
    images = [row for row in rows if is_rgb(row["layer"])]
    check(10, "%s : image RVB sans carré d'une seule bande (%d)" % (label, len(images)),
          images and all(row["symbols"] == 0 for row in images),
          [(row["name"], row["texts"]) for row in images])
    ramps = [text for row in rows for text in row["ramps"]]
    point = QLocale().decimalPoint()  # le séparateur des milliers ne compte pas
    long = [text for text in ramps if point in text and len(text.rsplit(point, 1)[1]) > 2]
    check(10, "%s : bornes de rampe arrondies %s" % (label, ramps), ramps and not long, long)


def check_band_labels(label, rows):
    """Bogue 15 : aucun intitulé de bande dans la légende (la rampe du MNT reste : bogue 10)."""
    bands = [(row["name"], text) for row in rows for text in [row["name"]] + row["texts"]
             if BAND_LABEL.match(text)]
    check(15, "%s : aucun intitulé « Band N (…) » dans la légende" % label, not bands, bands[:6])


# Couches masquées le temps de l'export « a3-deplie » : sans leurs 180 classes, la légende tient
# sans repli, et un repli ôterait de lui-même l'intitulé de bande (bogue 15).
UNFOLD_HIDDEN = ["occupation %d" % n for n in range(6)]


def set_visible(names, visible):
    root = project.layerTreeRoot()
    for layer in project.mapLayers().values():
        if layer.name() in names:
            root.findLayer(layer.id()).setItemVisibilityChecked(visible)


def check_unfolded(label, row):
    """Bogue 15 : la légende de « a3-deplie » n'est pas repliée (essai de `fit_legend` relevé) et
    le MNT et l'ombrage y gardent leur rampe."""
    rows = row.get("legend_rows") or []
    step = row.get("legend_step")
    rasters = {r["layer"].name(): r["symbols"] for r in rows if r["layer"].name() in ("mnt-25m", "ombrage")}
    check(15, "%s : légende dépliée (essai %s), MNT et ombrage avec leur rampe %s" % (label, step, rasters),
          step is not None and not step[2] and len(rasters) == 2 and all(n >= 1 for n in rasters.values()),
          [(r["name"], r["texts"]) for r in rows][:12])


def label_gaps(row):
    """Écart sur la page (mm), en x et en y, entre deux lignes de la grille `row`."""
    extent = QgsRectangle(row["extent"])
    if row["crs"] != row["map_crs"]:
        extent = QgsCoordinateTransform(row["map_crs"], row["crs"], project).transformBoundingBox(extent)
    frame = row["frame"]
    return (row["interval"][0] / extent.width() * frame[2], row["interval"][1] / extent.height() * frame[3])


def check_dense_grid(label, row, result):
    grids = row["grids"]
    labelled_grids = [g for g in grids if g["labels"]]
    lines = [g for g in grids if g["lines"]]
    if not labelled_grids or not lines:
        check(2, "%s : une grille tracée et une grille étiquetée" % label, False, grids)
        return
    gaps = label_gaps(labelled_grids[0])
    check(2, "%s : au moins %.0f mm entre deux étiquettes (relevé %.1f × %.1f mm)" % (label, MIN_LABEL_GAP_MM, *gaps),
          min(gaps) >= MIN_LABEL_GAP_MM)
    line_gaps = label_gaps(lines[0])
    if min(line_gaps) < DENSE_LINES_MM:
        width = lines[0]["width"]
        check(2, "%s : lignes à %.1f mm, trait allégé (%s mm, grille neuve %s mm)"
              % (label, min(line_gaps), width, DEFAULT_WIDTH), width is not None and width < DEFAULT_WIDTH)
    print("       avertissements : %s" % (result or {}).get("warnings"))


def check_reasonable_grid(label, row, result):
    grids = row["grids"]
    ok = (len(grids) == 1 and grids[0]["lines"] and grids[0]["labels"] and grids[0]["width"] == DEFAULT_WIDTH
          and not (result or {}).get("warnings"))
    check(2, "%s : une grille étiquetée, trait par défaut, aucun avertissement" % label, ok,
          ([(g["interval"], g["labels"], g["width"]) for g in grids], (result or {}).get("warnings")))


def check_added_surface(limits, bug=3, what="la couche ajoutée"):
    tree = [(n.layer(), n.isVisible()) for n in project.layerTreeRoot().findLayers()]
    names = [layer.name() for layer, _ in tree]
    index = names.index(limits.name())
    above = [layer.name() for layer, visible in tree[index + 1:]
             if visible and isinstance(layer, QgsVectorLayer)
             and layer.geometryType() in (Qgis.GeometryType.Point, Qgis.GeometryType.Line)]
    check(bug, "%s est sous les points et les lignes" % what, not above,
          "au-dessus de %s" % above)
    symbol = limits.renderer().symbol() if isinstance(limits.renderer(), QgsSingleSymbolRenderer) else None
    fill = symbol.symbolLayer(0).fillColor() if symbol is not None else None
    alpha = fill.alpha() * symbol.opacity() if fill is not None else 255
    check(bug, "%s : son remplissage laisse voir la carte (alpha %d)" % (what, alpha), alpha < 200)
    if bug == 3:
        print("       ordre (haut → bas) : %s" % names)


def count_villages(then):
    """Comme un plan précédent : décompte des villages par commune par le vrai geste, sortie
    écrite dans le dossier des données et ajoutée au projet par le geste lui-même."""
    out = os.path.join(data_dir, "103-analysis.count_points_in_polygon.gpkg")
    gesture = analysis.ProcessingGesture(analysis.ALGORITHMS["analysis.count_points_in_polygon"])
    keep.append(gesture)

    def done(result=None, error=None):
        layer = project.mapLayer(result["layer_id"]) if error is None else None
        check(7, "le geste analysis.count_points_in_polygon produit le décompte", layer is not None,
              error and (error.code, error.message))
        if layer is not None:
            check(12, "le décompte porte le nom du noyau, le résultat garde le radical",
                  layer.name() == COUNT_NAME and result["name"] == "103-analysis.count_points_in_polygon",
                  (layer.name(), result["name"]))
        state["count"] = layer
        QTimer.singleShot(0, protect(lambda: open_core_geojson(then)))

    gesture.start({"layer_id": state["limits"].id(), "points_layer_id": state["villages"].id(), "out": out,
                   "layer_name": COUNT_NAME}, done)


def open_core_geojson(then):
    """Comme un plan précédent : un GeoJSON de polygones écrit par le noyau (membre `crs` de 2008),
    ouvert par le vrai geste `layer.open_vector`."""
    path = os.path.join(data_dir, "104-terrain.viewshed-visible.geojson")
    ring = [[X0 + 20000, Y0 + 15000], [X0 + 45000, Y0 + 15000], [X0 + 45000, Y0 + 38000],
            [X0 + 20000, Y0 + 38000], [X0 + 20000, Y0 + 15000]]
    with open(path, "w", encoding="utf-8") as f:
        json.dump({"type": "FeatureCollection",
                   "crs": {"type": "name", "properties": {"name": "urn:ogc:def:crs:EPSG::%d" % EPSG}},
                   "features": [{"type": "Feature", "properties": {},
                                 "geometry": {"type": "Polygon", "coordinates": [ring]}}]}, f)
    calls = []
    vector_output.LayerOpenVectorGesture(schedule=lambda fn: fn()).start(
        {"path": path, "layer_name": GEOJSON_NAME}, lambda result=None, error=None: calls.append((result, error)))
    layer = (project.mapLayer(calls[0][0]["layer_id"])
             if len(calls) == 1 and calls[0][1] is None else None)
    check(7, "le geste layer.open_vector ouvre le GeoJSON du noyau", layer is not None, calls)
    if layer is not None:
        check(12, "le GeoJSON porte le nom du noyau, le résultat garde le radical",
              layer.name() == GEOJSON_NAME and calls[0][0]["name"] == "104-terrain.viewshed-visible",
              (layer.name(), calls[0][0]["name"]))
    state["geojson"] = layer
    then()


def _bottom(r):
    return r[1] + r[3]


def _overlap(a, b):
    return (min(a[0] + a[2], b[0] + b[2]) - max(a[0], b[0]) > 0.5
            and min(_bottom(a), _bottom(b)) - max(a[1], b[1]) > 0.5)


def data_share(row):
    xmin, ymin, xmax, ymax = row["extent"]
    shown = QgsRectangle(xmin, ymin, xmax, ymax).intersect(QgsRectangle(*DATA))
    if shown.isEmpty():
        return 0.0
    frame = row["map"]
    covered = shown.width() * shown.height() / ((xmax - xmin) * (ymax - ymin)) * frame[2] * frame[3]
    return covered / (row["page"][0] * row["page"][1])


def check_portrait(row):
    absent = [key for key in ("map", "legend", "scalebar", "arrow") if not row.get(key)]
    check(5, "A4 portrait : carte, légende, barre d'échelle et flèche présentes", not absent, absent)
    if absent:
        return
    w, h = row["page"]
    share = data_share(row)
    check(5, "A4 portrait : les données couvrent au moins 45 %% de la page (%.0f %%)" % (share * 100),
          w < h and share >= 0.45)
    carte = row["map"]
    below = [key for key in ("legend", "scalebar") if row[key][1] < _bottom(carte) - 0.5]
    check(5, "A4 portrait : légende et barre d'échelle sous la carte", not below,
          [(k, row[k]) for k in below] + [("carte", carte)])
    boxes = [("carte", carte), ("légende", row["legend"]), ("échelle", row["scalebar"])]
    boxes += [("texte « %s »" % text[:20], r) for text, r in row["labels"]]
    faults = []
    for name, r in boxes + [("flèche", row["arrow"])]:
        if r[0] < -0.5 or r[1] < -0.5 or r[0] + r[2] > w + 0.5 or _bottom(r) > h + 0.5:
            faults.append("%s hors de la page" % name)
    for i, (na, a) in enumerate(boxes):
        for nb, b in boxes[i + 1:]:
            if _overlap(a, b):
                faults.append("%s chevauche %s" % (na, nb))
    sources = max(row["labels"], key=lambda t: t[1][1])[1]
    if _bottom(row["legend"]) > sources[1] + 0.5:
        faults.append("la légende descend sur les sources")
    check(5, "A4 portrait : rien hors de la page ni chevauché, légende au-dessus des sources", not faults, faults)


def check_scalebar(label, row):
    """Bogue 8 : la barre d'échelle est posée, entière sur la page, chiffrée, et ne chevauche ni
    la carte, ni la légende, ni un texte, ni la bande des étiquettes du carroyage sous la carte."""
    bar = row.get("scalebar")
    if not bar:
        check(8, "%s : barre d'échelle posée" % label, False)
        return
    w, h = row["page"]
    labels = row.get("bar_labels") or []
    faults = []
    if bar[0] < -0.5 or bar[1] < -0.5 or bar[0] + bar[2] > w + 0.5 or _bottom(bar) > h + 0.5:
        faults.append("hors de la page %s" % (bar,))
    if len(labels) < 2 or len(set(labels)) != len(labels) or labels[-1] == labels[0]:
        faults.append("graduations %s" % labels)
    others = [("carte", row.get("map")), ("légende", row.get("legend"))]
    others += [("texte « %s »" % text[:20], r) for text, r in row["labels"]]
    faults += ["chevauche %s" % name for name, r in others if r and _overlap(bar, r)]
    band = max([g["label_band"] for g in row["grids"]] or [0.0])
    carte = row.get("map")
    under_map = carte and bar[0] < carte[0] + carte[2] and bar[0] + bar[2] > carte[0] and bar[1] >= carte[1]
    if under_map and bar[1] < _bottom(carte) + band - 0.2:
        faults.append("dans la bande des étiquettes du carroyage (%.1f mm sous la carte)" % band)
    check(8, "%s : barre d'échelle sur la page, graduations %s, sans chevauchement" % (label, labels),
          not faults, faults)


def bar_labels(scalebar):
    fmt = scalebar.numericFormat()
    context = QgsNumericFormatContext()
    step = scalebar.unitsPerSegment()
    return [fmt.formatDouble(step * k, context) for k in range(scalebar.numberOfSegments() + 1)]


def check_atlas_pages():
    state.pop("legend_step", None)
    mounted = layout_export.mount_atlas(state["sites"], "Sites", "nom")
    print("atlas : essai de légende retenu sur les pages %s" % (state.get("legend_step"),))
    try:
        atlas = mounted.layout.atlas()
        carte = [i for i in mounted.layout.items() if isinstance(i, QgsLayoutItemMap) and i.hasBackground()][0]
        scalebar = [i for i in mounted.layout.items() if isinstance(i, QgsLayoutItemScaleBar)][0]
        size = mounted.layout.pageCollection().page(0).pageSize()
        page_row = {"labels": [(i.text(), _rect(i)) for i in mounted.layout.items()
                               if isinstance(i, QgsLayoutItemLabel)],
                    "page": (size.width(), size.height())}
        for item in mounted.layout.items():
            if isinstance(item, QgsLayoutItemLabel) and item.text().startswith("Sources"):
                page_row["sources_need"] = needed_height(mounted.layout, item)
        check_sources("atlas", page_row)
        for index in range(mounted.page_count):
            atlas.seekTo(index)
            feature = atlas.layout().reportContext().feature()
            nom = feature["nom"]
            bb = feature.geometry().boundingBox()
            extent = carte.extent()
            w, h = bb.width(), bb.height()
            gaps = (bb.xMinimum() - extent.xMinimum(), extent.xMaximum() - bb.xMaximum(),
                    bb.yMinimum() - extent.yMinimum(), extent.yMaximum() - bb.yMaximum())
            margin = min(gaps[0], gaps[1]) >= 0.1 * w - 1e-6 and min(gaps[2], gaps[3]) >= 0.1 * h - 1e-6
            share = max(w / extent.width(), h / extent.height())
            check(4, "atlas « %s » : marge d'au moins 10 %% de chaque côté" % nom, margin, [round(g) for g in gaps])
            check_atlas_legend(nom, mounted.layout, extent)
            check(4, "atlas « %s » : l'entité occupe au plus 75 %% du cadre (%.0f %%)" % (nom, share * 100),
                  share <= 0.75)
            metres = scalebar.unitsPerSegment() * scalebar.numberOfSegments() * QgsUnitTypes.fromUnitToUnitFactor(
                scalebar.units(), Qgis.DistanceUnit.Meters)
            mm = metres / (extent.width() / carte.rect().width())
            labels = bar_labels(scalebar)
            check(4, "atlas « %s » : barre de 20 à 80 mm (%.0f mm), graduations %s distinctes" % (nom, mm, labels),
                  20 <= mm <= 80 and len(set(labels)) == len(labels) and labels[-1] != labels[0])
        state["atlas_pages"] = mounted.page_count
    finally:
        mounted.remove()


def legend_inside(layout, legend):
    """Bogue 24 : la légende dessinée sur la page reste dans sa place. Rend (dans la place, contenu
    dans le cadre, détail) : le cadre de l'élément est dans la place de la légende (A4 paysage), et le
    contenu que QGIS dessine (`legend_content_size`, filtre de la page compris) dans le cadre."""
    legend.refresh()
    if legend.resizeToContents():
        legend.adjustBoxSize()
    x, y, w, h = layout_export.page_frames(None)["legend"]
    pos, rect = legend.positionWithUnits(), legend.rect()
    cw, ch = layout_export.legend_content_size(layout, legend)
    tol = 0.5
    placed = (pos.x() >= x - tol and pos.y() >= y - tol and pos.x() + rect.width() <= x + w + tol
              and pos.y() + rect.height() <= y + h + tol)
    contained = cw <= rect.width() + tol and ch <= rect.height() + tol
    detail = "cadre %.1f × %.1f mm à (%.1f, %.1f), contenu %.1f × %.1f mm, place %.0f × %.0f mm" % (
        rect.width(), rect.height(), pos.x(), pos.y(), cw, ch, w, h)
    return placed, contained, detail


def check_atlas_legend(nom, layout, extent):
    """Bogue 10 : la légende de la page ne cite que des couches que la page dessine."""
    legend = [i for i in layout.items() if isinstance(i, QgsLayoutItemLegend)][0]
    layout_export.settle_legend_filter(layout, legend)
    # Une couche que le filtre de la page a vidée de ses nœuds n'est pas dessinée dans la légende.
    rows = [row for row in _legend_rows(legend) if row["texts"]]
    absent = []
    for row in rows:
        layer = row["layer"]
        if isinstance(layer, QgsVectorLayer):
            request = QgsFeatureRequest().setFilterRect(extent).setNoAttributes().setLimit(1)
            if next(layer.getFeatures(request), None) is None:
                absent.append(row["name"])
    check(10, "atlas « %s » : légende de %d couches, toutes dessinées sur la page" % (nom, len(rows)),
          rows and not absent and len(rows) < len(state["spatial"]), absent)
    check_band_labels("atlas « %s »" % nom, rows)
    placed, contained, detail = legend_inside(layout, legend)
    check(24, "atlas « %s » : légende dans sa place et dessinée entière (%s)" % (nom, detail),
          placed and contained, detail)


def page_count(path):
    with open(path, "rb") as f:
        data = f.read()
    node = re.search(rb"/Type\s*/Pages\s*/Kids\s*\[(.*?)\]\s*/Count\s+(\d+)", data, re.S)
    return int(node.group(2)) if node else None


def _default_width():
    witness = QgsLayoutItemMapGrid("témoin", QgsLayoutItemMap(QgsLayout(project)))
    return witness.lineSymbol().width()


DEFAULT_WIDTH = _default_width()

# -- exports -------------------------------------------------------------------------------------
UTM = {"kind": "projected", "epsg": EPSG}
CASES = [
    ("a3-paysage", {"page_size": "a3"}, "legend"),
    ("a4-portrait", {"page_size": "a4", "orientation": "portrait"}, "portrait"),
    ("utm-1-km", {"grid": dict(UTM, interval={"value": 1, "unit": "km"})}, "dense"),
    ("utm-10-km", {"grid": dict(UTM, interval={"value": 10, "unit": "km"})}, "reasonable"),
    ("graticule-0-01", {"grid": {"kind": "degrees", "interval": {"value": 0.01, "unit": "deg"}}}, "dense"),
    # Bogue 8 : A3 paysage, carroyage MGRS de 10 km ; zone et carrés écrits ici pour l'emprise du
    # projet (le noyau les remplit, hors de cette sonde : l'encart, dans la carte, ne touche pas la barre).
    ("mgrs-10-km-a3", {"page_size": "a3", "orientation": "landscape",
                       "grid": {"kind": "mgrs", "interval": {"value": 10, "unit": "km"}, "epsg": EPSG,
                                "squares": ["31T DJ", "31T EJ"]}}, "mgrs"),
    # Bogue 15 : légende dépliée (voir `UNFOLD_HIDDEN`).
    ("a3-deplie", {"page_size": "a3"}, "unfolded"),
]


def run(index):
    if index >= len(CASES):
        QTimer.singleShot(0, protect(run_atlas))
        return
    label, extra, kind = CASES[index]
    out = os.path.join(out_dir, "%s.pdf" % label)
    gesture = layout_export.LayoutExportGesture()
    keep.append(gesture)
    before = len(captures)

    def done(result=None, error=None):
        try:
            if error is not None or len(captures) == before:
                check({"legend": 1, "portrait": 5, "mgrs": 8, "unfolded": 15}.get(kind, 2), "%s : export" % label, False,
                      error and (error.code, error.message))
            else:
                pdfs.append(out)
                print("PDF %s : %s" % (label, out))
                row = captures[-1]
                check_scalebar(label, row)
                check_sources(label, row)
                check_band_labels(label, row.get("legend_rows") or [])
                if kind == "unfolded":
                    check_unfolded(label, row)
                if kind in ("legend", "portrait"):
                    check_legend(label, row.get("legend_rows"))
                if kind == "legend":
                    check_soft_outputs(label, row)
                if kind == "portrait":
                    check_portrait(row)
                elif kind == "dense":
                    check_dense_grid(label, row, result)
                elif kind == "reasonable":
                    check_reasonable_grid(label, row, result)
                elif kind == "mgrs":
                    check(8, "%s : encart des carrés MGRS posé" % label,
                          "grid_squares" in (result or {}).get("items", []) or any(
                              t.startswith("Carroyage MGRS") for t, _ in row["labels"]))
        except Exception:
            traceback.print_exc(file=sys.stdout)
            check(0, "%s : aucune exception" % label, False)
        if kind == "unfolded":
            set_visible(UNFOLD_HIDDEN, True)
        QTimer.singleShot(0, protect(lambda: run(index + 1)))

    state.pop("legend_step", None)  # l'essai relevé est celui de cet export, jamais d'un autre
    if kind == "unfolded":
        set_visible(UNFOLD_HIDDEN, False)
    try:
        gesture.start(dict({"title": "Projet chargé — occupation, réseau et sites", "out": out}, **extra), done)
    except BaseException:
        if kind == "unfolded":
            set_visible(UNFOLD_HIDDEN, True)  # les exports suivants voient tout le projet
        raise


def run_atlas():
    try:
        check_atlas_pages()
    except Exception as exc:
        traceback.print_exc(file=sys.stdout)
        check(4, "atlas : pages montées par mount_atlas", False, exc)
    state["atlas_done"] = False
    out = os.path.join(out_dir, "atlas.pdf")
    gesture = analysis.ProcessingGesture(analysis.ALGORITHMS["layout.export_atlas"])
    keep.append(gesture)

    def done(result=None, error=None):
        try:
            count = page_count(out) if os.path.isfile(out) else None
            check(4, "atlas : le geste écrit un PDF d'une page par site (%s pages)" % count,
                  error is None and count == len(SITES), error and (error.code, error.message))
            state["atlas_done"] = True
            dem = project.mapLayersByName("mnt-25m")[0]
            places = dem.renderer().legendSettings().numericFormat().numberDecimalPlaces()
            check(10, "atlas : la rampe du MNT du projet retrouve ses réglages (%d décimales)" % places,
                  places == state["dem_places"])
            if count:
                pdfs.append(out)
                print("PDF atlas : %s" % out)
        finally:
            QTimer.singleShot(0, QCoreApplication.quit)

    gesture.start({"title": "Sites", "coverage_layer_id": state["sites"].id(), "label_field": "nom",
                   "out": out}, done)


def protect(fn):
    def wrapper(*args, **kwargs):
        try:
            fn(*args, **kwargs)
        except Exception:
            traceback.print_exc(file=sys.stdout)
            check(0, "aucune exception dans la sonde", False)
            QTimer.singleShot(0, QCoreApplication.quit)

    return wrapper


def start():
    limits = build()
    if limits is None:
        check(7, "les limites, entrée du décompte, sont ouvertes", False)
        loaded()
        return
    state["limits"] = limits
    count_villages(loaded)


def loaded():
    layers = project.mapLayers().values()
    print("Projet : %d couches, dossier %s" % (len(layers), out_dir))
    check(0, "projet chargé : au moins 25 couches", len(layers) >= 25, len(layers))
    if state.get("limits") is not None:
        check_added_surface(state["limits"])
    for key, what in (("count", "le résultat d'analyse d'un plan précédent"),
                      ("geojson", "le GeoJSON du noyau d'un plan précédent")):
        if state.get(key) is not None:
            check_added_surface(state[key], 7, what)
    # Réglages de la rampe du MNT du projet, avant tout montage d'atlas (bogue 10).
    state["dem_places"] = project.mapLayersByName("mnt-25m")[0].renderer().legendSettings().numericFormat(
    ).numberDecimalPlaces()
    state["tree"] = project_state()
    state["spatial"] = sorted(layer.id() for layer in layers
                              if not (isinstance(layer, QgsVectorLayer) and not layer.isSpatial()))
    run(0)


def render_png(pdf):
    """Une PNG par page à côté du PDF (60 dpi), comme `gdal_translate --config GDAL_PDF_DPI 60`."""
    gdal.SetConfigOption("GDAL_PDF_DPI", "60")
    count = page_count(pdf) or 1
    for n in range(1, count + 1):
        src = pdf if count == 1 else "PDF:%d:%s" % (n, pdf)
        png = pdf[:-4] + ("" if count == 1 else "-page%d" % n) + ".png"
        gdal.Translate(png, src, format="PNG")
        print("PNG : %s" % png)


QTimer.singleShot(0, protect(start))
QTimer.singleShot(900000, QCoreApplication.quit)
QCoreApplication.exec()

for pdf in pdfs:
    try:
        render_png(pdf)
    except Exception as exc:  # rendu PNG indisponible : le PDF reste à regarder
        print("PNG non rendue pour %s : %s" % (pdf, exc))

if "tree" in state:
    check_project_untouched()
# Une sonde coupée par le délai ne conclut pas : chaque export doit avoir répondu.
check(0, "tous les exports ont répondu (%d PDF)" % len(pdfs),
      len(pdfs) == len(CASES) + 1 and state.get("atlas_done"))
failed = sorted({bug for bug, _, ok in checks if not ok})
verdict = bool(checks) and not failed
print("Bogues en échec : %s" % (", ".join(str(b) for b in failed) if failed else "aucun"))
print("RÉSULTAT :", "OK" if verdict else "ÉCHEC")
sys.exit(0 if verdict else 1)

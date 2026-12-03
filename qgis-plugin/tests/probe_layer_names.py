r"""Sonde manuelle sous le vrai QGIS : les couches créées portent le nom lisible que le noyau compose
(bogue 12 du backlog) et un style lisible (bogue 13).

À lancer avec le Python de QGIS (pas par `unittest` : le nom ne commence pas par `test`) :

    "C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat" qgis-plugin/tests/probe_layer_names.py [dossier]

Aucun noyau ni aucune donnée hors dépôt : un projet synthétique en Lambert-93 (gares, secteurs,
routes avec un champ `largeur`, un raster de pente et un raster de champ de vision écrits comme par
le noyau) est écrit dans `dossier` (sinon un dossier temporaire). Les vrais gestes posent cinq
couches, chacune avec le champ caché `layer_name` que le noyau leur passe : pente ouverte par
`layer.open_raster`, sélection `largeur ≥ 5,5`, tampon de 5 km, champ de vision ouvert par
`layer.open_raster`, nombre de gares par secteur. Les noms attendus sont ceux qu'assure le test
`layer_name::tests::the_examples_of_the_ticket` du noyau.

Contrôles : l'arbre des couches montre ces noms ; chaque résultat garde le radical du fichier sous
`name` ; chaque fichier garde son nom technique.

Bogue 13 : les couches vecteur reçoivent aussi le champ caché `layer_style`, le style par défaut
que compose `core/src/style/layer.rs`. Les enveloppes sont lues dans `fixtures/default-styles.json`,
que les tests du noyau comparent à `default_style` : sélection en contour rouge sombre épais sans
remplissage, tampon en voile bleu, décompte en dégradé jaune → rouge sur `NUMPOINTS` à 70 %, et
points hauts (un GeoJSON de points écrit comme par le noyau, ouvert par le vrai geste
`layer.open_vector`) en orange cerclé de noir. Pente et champ de vision reçoivent, par le vrai
geste `layer.set_style`, le style de résultat que la session dicte (`core/src/style/result.rs`) ;
ces deux styles-là sont recopiés à la main ci-dessous, d'après les tests de `result.rs`, et ne
sont vérifiés par aucun test : à recopier s'ils changent. Un dernier vecteur (un second tampon)
reçoit un dégradé sur un champ absent : l'étape réussit, la couche garde son rendu d'avant.
Enfin, un `layer.set_style` sur la sélection remplace le style par défaut. La carte est rendue en PNG (`carte.png` dans `dossier`), à regarder : chaque couche lisible,
le fond visible sous les zones.

Affiche l'arbre, puis `RÉSULTAT : OK` ou `RÉSULTAT : ÉCHEC`.
"""

import array
import json
import os
import shutil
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
    QgsApplication,
    QgsFeature,
    QgsField,
    QgsGeometry,
    QgsGraduatedSymbolRenderer,
    QgsMapRendererSequentialJob,
    QgsMapSettings,
    QgsPointXY,
    QgsProject,
    QgsRectangle,
    QgsSingleSymbolRenderer,
    QgsVectorFileWriter,
    QgsVectorLayer,
)
from qgis.PyQt.QtCore import QCoreApplication, QSize, QTimer, QVariant  # noqa: E402
from qgis.PyQt.QtGui import QColor  # noqa: E402

app = QgsApplication([], False)
QgsApplication.initQgis()
QgsApplication.processingRegistry().addProvider(QgsNativeAlgorithms())
import analysis  # noqa: E402
import raster_output  # noqa: E402
import style_gestures  # noqa: E402
import vector_output  # noqa: E402

EPSG = 2154
X0, Y0 = 650000, 6840000
folder = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="cassini-noms-")
os.makedirs(folder, exist_ok=True)
project = QgsProject.instance()
faults = []
done_rows = []  # (nom attendu, résultat)
placed = {}  # radical -> couche posée


def write_layer(name, geometry, fields, rows):
    """Écrit `rows` (géométrie, valeurs) dans un GeoPackage et l'ouvre comme couche de l'utilisateur."""
    path = os.path.join(folder, "%s.gpkg" % name.lower())
    memory = QgsVectorLayer("%s?crs=EPSG:%d" % (geometry, EPSG), name, "memory")
    memory.dataProvider().addAttributes(fields)
    memory.updateFields()
    features = []
    for geom, values in rows:
        f = QgsFeature(memory.fields())
        f.setGeometry(geom)
        f.setAttributes(values)
        features.append(f)
    memory.dataProvider().addFeatures(features)
    options = QgsVectorFileWriter.SaveVectorOptions()
    options.driverName = "GPKG"
    QgsVectorFileWriter.writeAsVectorFormatV3(memory, path, project.transformContext(), options)
    layer = QgsVectorLayer(path, name, "ogr")
    assert layer.isValid(), path
    project.addMapLayer(layer)
    return layer


# Secteur i (5 km de large) : 2i + 1 gares, pour que le décompte ait des valeurs à classer.
gares = write_layer("Gares", "Point", [QgsField("nom", QVariant.String)], [
    (QgsGeometry.fromPointXY(QgsPointXY(X0 + 5000 * i + 600 + 550 * j, Y0 + 1500 + 1100 * j)), ["G%d.%d" % (i, j)])
    for i in range(4)
    for j in range(2 * i + 1)
])
secteurs = write_layer("Secteurs", "Polygon", [QgsField("nom", QVariant.String)], [
    (QgsGeometry.fromRect(QgsRectangle(X0 + 5000 * i, Y0, X0 + 5000 * (i + 1), Y0 + 10000)), ["S%d" % i])
    for i in range(4)
])
routes = write_layer("Routes", "LineString", [QgsField("largeur", QVariant.Double)], [
    (QgsGeometry.fromPolylineXY([QgsPointXY(X0, Y0 + 1000 * i), QgsPointXY(X0 + 20000, Y0 + 1000 * i)]), [w])
    for i, w in enumerate([3.0, 5.5, 7.0, 4.0])
])


def write_slope(path):
    """Un GeoTIFF de pente en %, écrit comme par le noyau (sans-donnée -9999)."""
    write_raster(path, lambda x, y: float((x + y) % 60))


def write_raster(path, value):
    """Un GeoTIFF de 100 × 100 cellules de 200 m, valeur `value(x, y)`, sans-donnée -9999."""
    ds = gdal.GetDriverByName("GTiff").Create(path, 100, 100, 1, gdal.GDT_Float32)
    ds.SetGeoTransform((X0, 200, 0, Y0 + 20000, 0, -200))
    srs = osr.SpatialReference()
    srs.ImportFromEPSG(EPSG)
    ds.SetProjection(srs.ExportToWkt())
    band = ds.GetRasterBand(1)
    band.SetNoDataValue(-9999)
    band.WriteRaster(0, 0, 100, 100, array.array("f", [value(x, y) for y in range(100) for x in range(100)]).tobytes())
    ds = None


def write_viewshed(path):
    """Un GeoTIFF de champ de vision, écrit comme par le noyau : 1 visible, 0 masqué."""
    write_raster(path, lambda x, y: 1.0 if (x - 50) ** 2 + (y - 50) ** 2 < 900 and (x + y) % 7 else 0.0)


def immediate(fn):
    fn()


def opener(cls, stem, ext, writer, wanted, style=None):
    def run(then):
        path = os.path.join(folder, stem + ext)
        writer(path)
        calls = []
        params = {"path": path, "layer_name": wanted}
        if style is not None:
            params["layer_style"] = style
        cls(schedule=immediate).start(params,
                                      lambda result=None, error=None: calls.append((result, error)))
        record(stem, ext, wanted, calls[0] if calls else (None, "aucune réponse"))
        then()
    return run


def processing(command, stem, params, wanted, style=None):
    def run(then):
        out = os.path.join(folder, stem + ".gpkg")
        gesture = analysis.ProcessingGesture(analysis.ALGORITHMS[command])
        keep.append(gesture)

        def done(result=None, error=None):
            record(stem, ".gpkg", wanted, (result, error))
            QTimer.singleShot(0, guarded(then))

        hidden = {"out": out, "layer_name": wanted}
        if style is not None:
            hidden["layer_style"] = style
        gesture.start(dict(params, **hidden), done)
    return run


def record(stem, ext, wanted, outcome):
    result, error = outcome
    if error is not None:
        faults.append("%s : erreur %s" % (stem, getattr(error, "code", error)))
        return
    layer = project.mapLayer(result["layer_id"])
    if layer is None or layer.name() != wanted:
        faults.append("%s : couche nommée %r, attendu %r" % (stem, layer and layer.name(), wanted))
    if layer is None:
        return
    if result.get("name") != stem:
        faults.append("%s : le résultat porte name=%r, attendu le radical" % (stem, result.get("name")))
    if not os.path.isfile(os.path.join(folder, stem + ext)):
        faults.append("%s : fichier technique absent" % stem)
    placed[stem] = layer
    done_rows.append((wanted, result.get("name")))


# Styles par défaut composés par le noyau (`style::layer::default_style`, bogue 13), tels que les
# garde `fixtures/default-styles.json`.
with open(os.path.join(ROOT, "fixtures", "default-styles.json"), encoding="utf-8") as _f:
    ENVELOPES = {case["kind"]: case["envelope"] for case in json.load(_f)["cases"]}
SELECTION, ZONE, MEASURE, PEAKS = (ENVELOPES[k] for k in ("selection", "zone", "measure", "points"))
# Un dégradé que QGIS ne peut poser (champ absent) : rendu d'avant, étape réussie.
UNUSABLE = {"style": dict(MEASURE["style"], field="absent"), "opacity": 0.7}
# Styles de résultat que la session dicte après l'ouverture (`style::result`, bogue du fond noir) :
# recopiés à la main d'après les tests de `result.rs`, aucun test ne les compare.
SLOPE = {"kind": "result_ramp", "interpolation": "linear", "unit": "%", "transparent": [-9999.0],
         "stops": [{"value": 0.0, "color": "#ffffcc"}, {"value": 59.0, "color": "#800026"}], "opacity": 0.7}
VIEWSHED = {"kind": "result_ramp", "interpolation": "discrete", "transparent": [0.0, -9999.0],
            "stops": [{"value": 1.0, "color": "#b2182b", "label": "Visible"}], "opacity": 0.5}


def set_style(stem, style):
    """`layer.set_style` par le vrai geste, comme la session le dicte."""
    def run(then):
        calls = []
        layer = layer_of(stem)
        if layer is None:
            then()
            return
        style_gestures.SetStyleGesture(schedule=immediate).start(
            {"layer_id": layer.id(), "style": style},
            lambda result=None, error=None: calls.append((result, error)),
        )
        if not calls or calls[0][1] is not None:
            faults.append("%s : layer.set_style refusé %s" % (stem, calls and calls[0][1]))
        then()
    return run


keep = []
steps = [
    opener(raster_output.LayerOpenRasterGesture, "15-terrain.slope", ".tif", write_slope, "Pente (%) (étape 15)"),
    processing("analysis.select_by_attribute", "4-analysis.select_by_attribute",
               {"layer_id": routes.id(), "field": "largeur", "operator": "gte", "value": "5.5"},
               "Routes : largeur ≥ 5,5 (étape 4)", SELECTION),
    processing("analysis.buffer", "7-analysis.buffer",
               {"layer_id": gares.id(), "distance": {"value": 5, "unit": "km"}},
               "Zones à moins de 5 km de Gares (étape 7)", ZONE),
    opener(raster_output.LayerOpenRasterGesture, "9-terrain.viewshed", ".tif", write_viewshed,
           "Champ de vision, rayon 6 km (étape 9)"),
    processing("analysis.count_points_in_polygon", "11-analysis.count_points_in_polygon",
               {"layer_id": secteurs.id(), "points_layer_id": gares.id()},
               "Nombre de Gares par Secteurs (étape 11)", MEASURE),
    processing("analysis.buffer", "12-analysis.buffer",
               {"layer_id": gares.id(), "distance": {"value": 500, "unit": "m"}},
               "Zones à moins de 500 m de Gares (étape 12)", UNUSABLE),
    opener(vector_output.LayerOpenVectorGesture, "13-terrain.peaks", ".geojson",
           lambda path: shutil.copyfile(os.path.join(ROOT, "fixtures", "points-2154.geojson"), path),
           "Points hauts (étape 13)", PEAKS),
]
NAMED = len(steps)
steps += [set_style("15-terrain.slope", SLOPE), set_style("9-terrain.viewshed", VIEWSHED)]


def guarded(fn):
    def run():
        try:
            fn()
        except Exception:
            traceback.print_exc()
            faults.append("exception")
            report()
    return run


def layer_of(stem):
    """La couche posée par l'étape `stem`, ou None (un défaut est noté) si elle ne l'a pas été."""
    layer = placed.get(stem)
    if layer is None:
        faults.append("%s : aucune couche posée" % stem)
    return layer


def chain(i=0):
    if i >= len(steps):
        finish()
        return
    steps[i](lambda: chain(i + 1))


def hex_of(color):
    return color.name().lower()


def check_styles():
    """Les styles posés, lus sur les couches du projet (bogue 13)."""
    def single(stem):
        layer = layer_of(stem)
        if layer is None:
            return None
        renderer = layer.renderer()
        if not isinstance(renderer, QgsSingleSymbolRenderer):
            faults.append("%s : rendu %s, symbole unique attendu" % (stem, type(renderer).__name__))
            return None
        return renderer.symbol()

    symbol = single("4-analysis.select_by_attribute")
    # Une sélection de lignes : le trait prend la couleur du contour, opaque.
    if symbol is not None and (hex_of(symbol.color()) != "#bd0026" or abs(symbol.opacity() - 1.0) > 1e-6):
        faults.append("sélection : %s à %.2f, attendu #bd0026 opaque" % (hex_of(symbol.color()), symbol.opacity()))
    symbol = single("13-terrain.peaks")
    if symbol is not None:
        fill = hex_of(symbol.symbolLayer(0).fillColor())
        stroke = hex_of(symbol.symbolLayer(0).strokeColor())
        if (fill, stroke) != ("#fd8d3c", "#000000"):
            faults.append("points hauts : %s cerclés de %s, attendu #fd8d3c cerclés de #000000" % (fill, stroke))
    symbol = single("7-analysis.buffer")
    if symbol is not None:
        fill = hex_of(symbol.symbolLayer(0).fillColor())
        stroke = hex_of(symbol.symbolLayer(0).strokeColor())
        if (fill, stroke) != ("#9ecae1", "#08519c") or abs(symbol.opacity() - 0.5) > 1e-6:
            faults.append("tampon : %s/%s à %.2f, attendu voile #9ecae1, contour #08519c, 0,5" % (fill, stroke, symbol.opacity()))
    count = layer_of("11-analysis.count_points_in_polygon")
    if count is None:
        return
    renderer = count.renderer()
    if not isinstance(renderer, QgsGraduatedSymbolRenderer) or renderer.classAttribute() != "NUMPOINTS":
        faults.append("décompte : rendu %s, dégradé sur NUMPOINTS attendu" % type(renderer).__name__)
    else:
        colors = [hex_of(r.symbol().color()) for r in renderer.ranges()]
        print("Décompte : %d classes %s" % (len(colors), colors))
        if len(colors) < 2 or colors[0] != "#ffffcc" or colors[-1] != "#800026":
            faults.append("décompte : classes %s, attendu de #ffffcc à #800026" % colors)
    if abs(count.opacity() - MEASURE["opacity"]) > 1e-6:
        faults.append("décompte : opacité de couche %.2f, attendu %.2f" % (count.opacity(), MEASURE["opacity"]))
    unusable = layer_of("12-analysis.buffer")
    if unusable is not None and (
        isinstance(unusable.renderer(), QgsGraduatedSymbolRenderer) or abs(unusable.opacity() - 1.0) > 1e-6
    ):
        faults.append("tampon au style inapplicable : rendu changé")
    for stem in ("15-terrain.slope", "9-terrain.viewshed"):
        layer = layer_of(stem)
        if layer is None:
            continue
        renderer = layer.renderer()
        if renderer is None or renderer.type() != "singlebandpseudocolor":
            faults.append("%s : rendu %s, pseudo-couleur attendue" % (stem, renderer and renderer.type()))


def check_set_style_wins():
    """Un `layer.set_style` ultérieur remplace le style par défaut."""
    stem = "4-analysis.select_by_attribute"
    set_style(stem, {"kind": "single", "stroke": "#000000", "width_mm": 0.4})(lambda: None)
    if stem not in placed:
        return
    symbol = placed[stem].renderer().symbol()
    if hex_of(symbol.color()) != "#000000" or abs(symbol.opacity() - 1.0) > 1e-6:
        faults.append("set_style après le défaut : %s à %.2f" % (hex_of(symbol.color()), symbol.opacity()))


def render_map(path):
    """La carte entière en PNG, couches dans l'ordre de l'arbre."""
    settings = QgsMapSettings()
    layers = [node.layer() for node in project.layerTreeRoot().findLayers()]
    settings.setLayers(layers)
    settings.setDestinationCrs(gares.crs())
    settings.setExtent(QgsRectangle(X0 - 1000, Y0 - 6000, X0 + 21000, Y0 + 21000))
    settings.setOutputSize(QSize(1100, 1350))
    settings.setBackgroundColor(QColor("#ffffff"))
    job = QgsMapRendererSequentialJob(settings)
    job.start()
    job.waitForFinished()
    job.renderedImage().save(path, "PNG")
    print("PNG : %s" % path)


def finish():
    try:
        check_styles()
        render_map(os.path.join(folder, "carte.png"))
        check_set_style_wins()
        render_map(os.path.join(folder, "carte-apres-set-style.png"))
    except Exception:
        traceback.print_exc()
        faults.append("exception pendant les contrôles")
    report()


def report():
    """Arbre, fichiers et verdict ; toujours une ligne `RÉSULTAT`, puis fin."""
    print("Arbre des couches (haut → bas) :")
    for node in project.layerTreeRoot().findLayers():
        print("  - %s" % node.layer().name())
    print("Fichiers : %s" % sorted(f for f in os.listdir(folder) if f[0].isdigit()))
    for wanted, stem in done_rows:
        print("  %-45s ← fichier %s" % (wanted, stem))
    if faults:
        print("Défauts : %s" % faults)
    print("RÉSULTAT : %s" % ("OK" if not faults and len(done_rows) == NAMED else "ÉCHEC"))
    QCoreApplication.quit()


QTimer.singleShot(0, guarded(chain))
app.exec_()

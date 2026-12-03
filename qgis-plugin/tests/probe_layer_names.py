r"""Sonde manuelle sous le vrai QGIS : les couches créées portent le nom lisible que le noyau compose
(bogue 12 du backlog).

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
`name` ; chaque fichier garde son nom technique. Affiche l'arbre, puis `RÉSULTAT : OK` ou
`RÉSULTAT : ÉCHEC`.
"""

import array
import os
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
    QgsPointXY,
    QgsProject,
    QgsRectangle,
    QgsVectorFileWriter,
    QgsVectorLayer,
)
from qgis.PyQt.QtCore import QCoreApplication, QTimer, QVariant  # noqa: E402

app = QgsApplication([], False)
QgsApplication.initQgis()
QgsApplication.processingRegistry().addProvider(QgsNativeAlgorithms())
import analysis  # noqa: E402
import raster_output  # noqa: E402

EPSG = 2154
X0, Y0 = 650000, 6840000
folder = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="cassini-noms-")
os.makedirs(folder, exist_ok=True)
project = QgsProject.instance()
faults = []
done_rows = []  # (nom attendu, résultat)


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


gares = write_layer("Gares", "Point", [QgsField("nom", QVariant.String)], [
    (QgsGeometry.fromPointXY(QgsPointXY(X0 + 2000 + 3000 * i, Y0 + 2000 + 2500 * (i % 3))), ["G%d" % i])
    for i in range(6)
])
secteurs = write_layer("Secteurs", "Polygon", [QgsField("nom", QVariant.String)], [
    (QgsGeometry.fromRect(QgsRectangle(X0 + 10000 * i, Y0, X0 + 10000 * (i + 1), Y0 + 10000)), ["S%d" % i])
    for i in range(2)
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


def opener(cls, stem, ext, writer, wanted):
    def run(then):
        path = os.path.join(folder, stem + ext)
        writer(path)
        calls = []
        cls(schedule=immediate).start({"path": path, "layer_name": wanted},
                                      lambda result=None, error=None: calls.append((result, error)))
        record(stem, ext, wanted, calls[0] if calls else (None, "aucune réponse"))
        then()
    return run


def processing(command, stem, params, wanted):
    def run(then):
        out = os.path.join(folder, stem + ".gpkg")
        gesture = analysis.ProcessingGesture(analysis.ALGORITHMS[command])
        keep.append(gesture)

        def done(result=None, error=None):
            record(stem, ".gpkg", wanted, (result, error))
            QTimer.singleShot(0, guarded(then))

        gesture.start(dict(params, out=out, layer_name=wanted), done)
    return run


def record(stem, ext, wanted, outcome):
    result, error = outcome
    if error is not None:
        faults.append("%s : erreur %s" % (stem, getattr(error, "code", error)))
        return
    layer = project.mapLayer(result["layer_id"])
    if layer is None or layer.name() != wanted:
        faults.append("%s : couche nommée %r, attendu %r" % (stem, layer and layer.name(), wanted))
    if result.get("name") != stem:
        faults.append("%s : le résultat porte name=%r, attendu le radical" % (stem, result.get("name")))
    if not os.path.isfile(os.path.join(folder, stem + ext)):
        faults.append("%s : fichier technique absent" % stem)
    done_rows.append((wanted, result.get("name")))


keep = []
steps = [
    opener(raster_output.LayerOpenRasterGesture, "15-terrain.slope", ".tif", write_slope, "Pente (%) (étape 15)"),
    processing("analysis.select_by_attribute", "4-analysis.select_by_attribute",
               {"layer_id": routes.id(), "field": "largeur", "operator": "gte", "value": "5.5"},
               "Routes : largeur ≥ 5,5 (étape 4)"),
    processing("analysis.buffer", "7-analysis.buffer",
               {"layer_id": gares.id(), "distance": {"value": 5, "unit": "km"}},
               "Zones à moins de 5 km de Gares (étape 7)"),
    opener(raster_output.LayerOpenRasterGesture, "9-terrain.viewshed", ".tif", write_viewshed,
           "Champ de vision, rayon 6 km (étape 9)"),
    processing("analysis.count_points_in_polygon", "11-analysis.count_points_in_polygon",
               {"layer_id": secteurs.id(), "points_layer_id": gares.id()},
               "Nombre de Gares par Secteurs (étape 11)"),
]


def guarded(fn):
    def run():
        try:
            fn()
        except Exception:
            traceback.print_exc()
            faults.append("exception")
            QCoreApplication.quit()
    return run


def chain(i=0):
    if i >= len(steps):
        finish()
        return
    steps[i](lambda: chain(i + 1))


def finish():
    print("Arbre des couches (haut → bas) :")
    for node in project.layerTreeRoot().findLayers():
        print("  - %s" % node.layer().name())
    print("Fichiers : %s" % sorted(f for f in os.listdir(folder) if f[0].isdigit()))
    for wanted, stem in done_rows:
        print("  %-45s ← fichier %s" % (wanted, stem))
    if faults:
        print("Défauts : %s" % faults)
    print("RÉSULTAT : %s" % ("OK" if not faults and len(done_rows) == len(steps) else "ÉCHEC"))
    QCoreApplication.quit()


QTimer.singleShot(0, guarded(chain))
app.exec_()

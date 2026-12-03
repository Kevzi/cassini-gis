r"""Sonde manuelle sous le vrai QGIS : cadrage et barre d'échelle de chaque page d'atlas (bogue 4 du
backlog).

À lancer avec le Python de QGIS (pas par `unittest` : le nom ne commence pas par `test`) :

    "C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat" qgis-plugin/tests/probe_atlas_framing.py

Avec `QT_QPA_PLATFORM=windows`, les textes du PDF sont rendus dans les vraies polices.

Aucun noyau ni aucune donnée hors dépôt : un fond d'image synthétique (GeoTIFF de 6 × 4 km en
Lambert-93, écrit dans un dossier temporaire), une route et quatre entités de couverture — trois
parcelles de quelques hectares ou moins (200 × 150 m, 300 × 250 m, un bâti de 40 × 30 m) et un
massif de 2,5 × 1,5 km. Contrôles, relevés page par page sur la mise en page montée par
`mount_atlas` :

1. l'entité est dans le cadre avec une marge : de chaque côté, au moins 10 % de son étendue, et
   elle n'occupe pas plus de 75 % du cadre dans un sens ni dans l'autre ;
2. l'échelle de la page ne descend pas sous l'échelle plancher (`ATLAS_MIN_SCALE`) ;
3. la barre d'échelle est chiffrée : entre 20 et 80 mm de long, et ses graduations, écrites
   comme QGIS les écrit, sont toutes différentes, la dernière non nulle ;
4. le vrai geste `layout.export_atlas` écrit un PDF de quatre pages (chemin imprimé, pour le
   regarder) et le projet est inchangé.

Termine par `RÉSULTAT : OK` ou `RÉSULTAT : ÉCHEC`.
"""

import math
import os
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
    QgsCoordinateReferenceSystem,
    QgsFeature,
    QgsGeometry,
    QgsLayoutItemScaleBar,
    QgsNumericFormatContext,
    QgsProject,
    QgsRasterLayer,
    QgsUnitTypes,
    QgsVectorLayer,
)
from qgis.PyQt.QtCore import QCoreApplication, QTimer  # noqa: E402

app = QgsApplication([], False)
QgsApplication.initQgis()
QgsApplication.processingRegistry().addProvider(QgsNativeAlgorithms())
import analysis  # noqa: E402
import layout_export  # noqa: E402

work = tempfile.mkdtemp(prefix="cassini-atlas-cadrage-")
project = QgsProject.instance()
project.setCrs(QgsCoordinateReferenceSystem("EPSG:2154"))
checks = []
outcomes = {}
X0, Y0 = 900000, 6500000


def check(label, condition, detail=""):
    checks.append((label, bool(condition)))
    print(("ok     " if condition else "ECHEC  ") + label + (" : %s" % (detail,) if detail and not condition else ""))


def finish():
    QTimer.singleShot(0, QCoreApplication.quit)


def protect(fn):
    def wrapper(*args, **kwargs):
        try:
            fn(*args, **kwargs)
        except Exception:
            traceback.print_exc()
            check("aucune exception dans la sonde", False)
            finish()

    return wrapper


# -- fond d'image : un relief ondulé, 6 × 4 km à 10 m ------------------------------------------------
fond_path = os.path.join(work, "fond.tif")
cols, rows_ = 600, 400
ds = gdal.GetDriverByName("GTiff").Create(fond_path, cols, rows_, 1, gdal.GDT_Byte)
ds.SetGeoTransform((X0, 10, 0, Y0 + 4000, 0, -10))
srs = osr.SpatialReference()
srs.ImportFromEPSG(2154)
ds.SetProjection(srs.ExportToWkt())
values = bytearray()
for r in range(rows_):
    for c in range(cols):
        v = 128 + 60 * math.sin(c / 23.0) * math.cos(r / 17.0) + 40 * math.sin((c + r) / 71.0)
        values.append(max(0, min(255, int(v))))
ds.GetRasterBand(1).WriteRaster(0, 0, cols, rows_, bytes(values))
ds = None
fond = QgsRasterLayer(fond_path, "fond")
check("fond d'image lisible", fond.isValid())

route = QgsVectorLayer("LineString?crs=EPSG:2154", "route", "memory")
f = QgsFeature(route.fields())
f.setGeometry(QgsGeometry.fromWkt("LINESTRING(%d %d, %d %d, %d %d)" % (X0, Y0 + 300, X0 + 3000, Y0 + 2200, X0 + 6000, Y0 + 3900)))
route.dataProvider().addFeatures([f])

coverage = QgsVectorLayer("Polygon?field=nom:string&crs=EPSG:2154", "parcelles", "memory")
SHAPES = (
    ("Parcelle 3 ha", 1000, 1000, 200, 150),
    ("Parcelle 7 ha", 800, 2800, 300, 250),  # hors du massif
    ("Bâti", 5000, 3000, 40, 30),  # hors du massif
    ("Massif", 2000, 500, 2500, 1500),
)
features = []
for nom, x, y, w, h in SHAPES:
    feature = QgsFeature(coverage.fields())
    feature.setAttributes([nom])
    x0, y0 = X0 + x, Y0 + y
    feature.setGeometry(QgsGeometry.fromWkt(
        "POLYGON((%d %d,%d %d,%d %d,%d %d,%d %d))" % (x0, y0, x0 + w, y0, x0 + w, y0 + h, x0, y0 + h, x0, y0)
    ))
    features.append(feature)
coverage.dataProvider().addFeatures(features)
for layer in (fond, route, coverage):  # la couverture en haut de la légende
    project.addMapLayer(layer)
layer_ids_before = sorted(project.mapLayers())
layouts_before = len(project.layoutManager().layouts())


def bar_labels(scalebar):
    """Graduations de la barre (à droite du zéro), écrites par le format numérique de la barre."""
    fmt = scalebar.numericFormat()
    context = QgsNumericFormatContext()
    step = scalebar.unitsPerSegment()
    return [fmt.formatDouble(step * k, context) for k in range(scalebar.numberOfSegments() + 1)]


# -- 1 à 3. page par page, sur la mise en page montée --------------------------------------------------
def step_pages():
    mounted = layout_export.mount_atlas(coverage, "Atlas", "nom")
    try:
        atlas = mounted.layout.atlas()
        carte = [i for i in mounted.layout.items() if i.__class__.__name__ == "QgsLayoutItemMap"][0]
        scalebar = [i for i in mounted.layout.items() if isinstance(i, QgsLayoutItemScaleBar)][0]
        check("quatre pages", mounted.page_count == 4, mounted.page_count)
        for index in range(mounted.page_count):
            atlas.seekTo(index)
            feature = atlas.layout().reportContext().feature()
            nom = feature["nom"]
            box = feature.geometry().boundingBox()
            extent = carte.extent()
            w, h = box.width(), box.height()
            gaps = (box.xMinimum() - extent.xMinimum(), extent.xMaximum() - box.xMaximum(),
                    box.yMinimum() - extent.yMinimum(), extent.yMaximum() - box.yMaximum())
            margin_ok = min(gaps[0], gaps[1]) >= 0.1 * w - 1e-6 and min(gaps[2], gaps[3]) >= 0.1 * h - 1e-6
            share = max(w / extent.width(), h / extent.height())
            check("%s : entité dans le cadre avec une marge d'au moins 10 %%" % nom, margin_ok,
                  ("écarts", [round(g, 1) for g in gaps], "entité", (w, h)))
            check("%s : l'entité occupe au plus 75 %% du cadre" % nom, share <= 0.75, round(share, 3))
            scale = carte.scale()
            floor = getattr(layout_export, "ATLAS_MIN_SCALE", 1)
            check("%s : échelle 1:%d, pas sous le plancher 1:%d" % (nom, round(scale), floor),
                  scale >= floor * 0.999, scale)
            # Longueur sur la page : mètres de la barre / mètres par millimètre de la carte.
            metres = scalebar.unitsPerSegment() * scalebar.numberOfSegments() * QgsUnitTypes.fromUnitToUnitFactor(
                scalebar.units(), Qgis.DistanceUnit.Meters)
            mm = metres / (extent.width() / carte.rect().width())
            labels = bar_labels(scalebar)
            print("       %s : 1:%d, cadre %.0f × %.0f m, barre %.1f mm, graduations %s %s"
                  % (nom, round(scale), extent.width(), extent.height(), mm, labels, scalebar.unitLabel()))
            check("%s : barre de 20 à 80 mm" % nom, 20 <= mm <= 80, round(mm, 1))
            check("%s : graduations toutes différentes, la dernière non nulle" % nom,
                  len(set(labels)) == len(labels) and labels[-1] != labels[0], labels)
    finally:
        mounted.remove()
    step_export()


# -- 4. le vrai geste ------------------------------------------------------------------------------------
def step_export():
    gesture = analysis.ProcessingGesture(analysis.ALGORITHMS["layout.export_atlas"])
    outcomes["_g"] = gesture

    def done(result=None, error=None):
        outcomes["atlas"] = (result, error)
        QTimer.singleShot(0, protect(step_export_done))

    gesture.start({"title": "Atlas des parcelles", "coverage_layer_id": coverage.id(), "label_field": "nom",
                   "out": os.path.join(work, "1-layout.export_atlas.pdf")}, done)


def page_count(path):
    with open(path, "rb") as f:
        data = f.read()
    node = re.search(rb"/Type\s*/Pages\s*/Kids\s*\[(.*?)\]\s*/Count\s+(\d+)", data, re.S)
    return int(node.group(2)) if node else None


def step_export_done():
    result, error = outcomes["atlas"]
    check("geste : pas d'erreur", error is None, error and (error.code, error.message))
    path = os.path.join(work, "1-layout.export_atlas.pdf")
    if result is not None:
        check("geste : un PDF de quatre pages", page_count(path) == 4 and result["page_count"] == 4,
              (page_count(path), result))
        print("PDF :", path)
    check("le projet est inchangé (couches, mises en page)",
          sorted(project.mapLayers()) == layer_ids_before and len(project.layoutManager().layouts()) == layouts_before)
    finish()


QTimer.singleShot(0, protect(step_pages))
QTimer.singleShot(180000, lambda: (check("sonde terminée à temps", False), finish()))
app.exec()

failed = [label for label, ok in checks if not ok]
verdict = bool(checks) and not failed
print("RÉSULTAT :", "OK" if verdict else "ÉCHEC (%s)" % ", ".join(failed))
QgsApplication.exitQgis()
sys.exit(0 if verdict else 1)

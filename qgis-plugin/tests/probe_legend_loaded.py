"""Sonde manuelle sous le vrai QGIS : la légende du PDF d'un projet chargé (bogue 1 du backlog).

À lancer avec le Python de QGIS (pas par `unittest` : le nom ne commence pas par `test`) :

    "C:\\Program Files\\QGIS 3.44.15\\bin\\python-qgis-ltr.bat" qgis-plugin/tests/probe_legend_loaded.py

Aucun noyau ni aucune donnée hors dépôt : un projet en mémoire (Lambert-93) de 23 couches — six
couches catégorisées de 30 classes, des couches à symbole unique (points, lignes, polygones), le
MNT de test `fixtures/mnt-plan-incline-2154.tif`, un tableau sans géométrie (comme un CSV ouvert
avec `table`) et trois sorties de plans précédents encore sous leur nom de fichier
(« 100-analysis.dissolve »). Contrôles, relevés sur la légende juste avant l'export :

1. projet chargé : la légende est repliée (aucune légende dépliée ne tient), et pourtant chaque
   couche dessinée y garde au moins un symbole ; le tableau n'y figure pas ; aucune sortie n'y est
   nommée par son nom technique, chacune l'est « Résultat de l'étape N » ;
2. petit projet (légende dépliée) : le tableau n'y figure pas non plus, et la sortie d'un plan
   précédent y est nommée « Résultat de l'étape N » ;
3. après les exports, les couches du projet gardent leur nom.

Les chemins des PDF sont imprimés, pour les regarder ; une image PNG de chaque page est écrite à côté.
"""

import os
import re
import sys
import tempfile
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "qgis-plugin", "cassini_qgis"))
DEM = os.path.join(ROOT, "fixtures", "mnt-plan-incline-2154.tif")

from qgis.core import (  # noqa: E402
    QgsApplication,
    QgsCategorizedSymbolRenderer,
    QgsCoordinateReferenceSystem,
    QgsFeature,
    QgsGeometry,
    QgsLayoutExporter,
    QgsLayoutItemLegend,
    QgsProject,
    QgsRasterLayer,
    QgsRendererCategory,
    QgsSimpleLegendNode,
    QgsSymbol,
    QgsVectorLayer,
)
from qgis.PyQt.QtCore import QCoreApplication, Qt, QTimer  # noqa: E402

app = QgsApplication([], False)
QgsApplication.initQgis()
import layout_export  # noqa: E402

project = QgsProject.instance()
out_dir = tempfile.mkdtemp(prefix="cassini-legende-")
TECHNICAL = re.compile(r"^\d+-[a-z][a-z0-9_]*\.[a-z0-9_.]+")
results = []
legends = []  # relevé de chaque légende au moment de l'export


def _spy_export(self, *args, **kwargs):
    for item in self.layout().items():
        if isinstance(item, QgsLayoutItemLegend):
            model = item.model()
            rows = []
            for node in model.rootGroup().findLayers():
                shown = model.layerLegendNodes(node)
                symbols = [n for n in shown if not isinstance(n, QgsSimpleLegendNode)]
                texts = [str(n.data(Qt.ItemDataRole.DisplayRole) or "") for n in shown]
                rows.append({
                    "layer": node.layer(),
                    "name": node.name(),
                    "symbols": len(symbols),
                    "texts": texts,
                })
            legends.append(rows)
    result = _export_to_pdf(self, *args, **kwargs)
    # Image de la page, à côté du PDF, pour lire les noms de la légende (le rendu du PDF par
    # `gdal_translate` montre les symboles, mais pas toujours le texte).
    if args and isinstance(args[0], str):
        # Rendu de la page en image, enregistré par Qt : `exportToImage` fait géoréférencer la PNG
        # par GDAL, qui ne sait pas la réécrire (« ERROR 6 »).
        self.renderPageToImage(0).save(args[0][:-4] + ".png")
    return result


_export_to_pdf = QgsLayoutExporter.exportToPdf
QgsLayoutExporter.exportToPdf = _spy_export


def square(layer, x, y, size=40):
    f = QgsFeature(layer.fields())
    f.setGeometry(QgsGeometry.fromWkt(
        "POLYGON((%d %d,%d %d,%d %d,%d %d,%d %d))" % (x, y, x + size, y, x + size, y + size, x, y + size, x, y)))
    return f


def build(loaded):
    """Projet en mémoire ; `loaded` : 23 couches, sinon quatre (une couche, le tableau, une sortie,
    le MNT)."""
    project.clear()
    project.setCrs(QgsCoordinateReferenceSystem("EPSG:2154"))
    x0, y0 = 652000, 6850000
    # Le MNT d'abord : chaque couche ajoutée se pose au-dessus, il reste en fond.
    dem = QgsRasterLayer(DEM, "mnt", "gdal")
    assert dem.isValid(), "MNT de test illisible"
    project.addMapLayer(dem)
    if loaded:
        for n in range(6):
            layer = QgsVectorLayer("Polygon?crs=EPSG:2154&field=v:string", "occupation %d" % n, "memory")
            features = []
            for k in range(30):
                f = square(layer, x0 + (k % 10) * 40, y0 + (k // 10) * 40 + n * 2, 30)
                f.setAttribute("v", "c%02d" % k)
                features.append(f)
            layer.dataProvider().addFeatures(features)
            layer.setRenderer(QgsCategorizedSymbolRenderer("v", [
                QgsRendererCategory("c%02d" % k, QgsSymbol.defaultSymbol(layer.geometryType()),
                                    "Classe d'occupation numéro %02d" % k)
                for k in range(30)
            ]))
            project.addMapLayer(layer)
        for n in range(12):
            kind = ("Point", "LineString", "Polygon")[n % 3]
            layer = QgsVectorLayer("%s?crs=EPSG:2154" % kind, "thème %02d" % n, "memory")
            f = QgsFeature(layer.fields())
            x, y = x0 + 20 * n, y0 + 150 + 10 * n
            wkt = {"Point": "POINT(%d %d)" % (x, y), "LineString": "LINESTRING(%d %d,%d %d)" % (x, y, x + 60, y + 30),
                   "Polygon": "POLYGON((%d %d,%d %d,%d %d,%d %d))" % (x, y, x + 30, y, x + 30, y + 30, x, y)}[kind]
            f.setGeometry(QgsGeometry.fromWkt(wkt))
            layer.dataProvider().addFeatures([f])
            project.addMapLayer(layer)
    else:
        layer = QgsVectorLayer("Polygon?crs=EPSG:2154", "parcelles", "memory")
        layer.dataProvider().addFeatures([square(layer, x0 + 50, y0 + 50)])
        project.addMapLayer(layer)
    table = QgsVectorLayer("None?field=nom:string&field=valeur:double", "gares-table", "memory")
    row = QgsFeature(table.fields())
    row.setAttributes(["Gare", 1.0])
    table.dataProvider().addFeatures([row])
    project.addMapLayer(table)
    for name in (["100-analysis.dissolve", "101-analysis.buffer", "102-terrain.viewshed-visible"]
                 if loaded else ["7-analysis.buffer"]):
        layer = QgsVectorLayer("Polygon?crs=EPSG:2154", name, "memory")
        layer.dataProvider().addFeatures([square(layer, x0 + 200, y0 + 200, 60)])
        project.addMapLayer(layer)


def check(rows, step_collapsed, want_collapsed):
    """Liste des défauts de la légende relevée."""
    faults = []
    if step_collapsed is not want_collapsed:
        faults.append("légende %s repliée" % ("non" if want_collapsed else "à tort"))
    for row in rows:
        layer = row["layer"]
        if isinstance(layer, QgsVectorLayer) and not layer.isSpatial():
            faults.append("tableau sans géométrie dans la légende : %s" % layer.name())
            continue
        if row["symbols"] < 1:
            faults.append("couche sans symbole : %s" % row["name"])
        for text in [row["name"]] + row["texts"]:
            if TECHNICAL.match(text):
                faults.append("nom technique : %s" % text)
        if TECHNICAL.match(layer.name()):
            step = layer.name().split("-", 1)[0]
            wanted = "Résultat de l'étape %s" % step
            if wanted not in [row["name"]] + row["texts"]:
                faults.append("sortie mal nommée : %s → %s" % (layer.name(), row["name"]))
    return faults


def run(loaded, label, then):
    build(loaded)
    names = sorted(l.name() for l in project.mapLayers().values())
    out = os.path.join(out_dir, "%s.pdf" % label)
    gesture = layout_export.LayoutExportGesture()

    def done(result=None, error=None):
        try:
            if error is not None:
                results.append((label, error.code, False))
            else:
                backend = gesture._backend
                faults = check(legends[-1], bool(backend.legend_step[2]), loaded)
                kept = sorted(l.name() for l in project.mapLayers().values()) == names
                if not kept:
                    faults.append("noms des couches du projet changés")
                results.append((label, faults or "ok", not faults))
                print("PDF %s : %s" % (label, out))
        except Exception:
            traceback.print_exc()
            results.append((label, "exception", False))
        QTimer.singleShot(0, then)

    gesture.start({"title": "Carte", "out": out}, done)


QTimer.singleShot(0, lambda: run(True, "projet-charge", lambda: run(False, "petit-projet", QCoreApplication.quit)))
QTimer.singleShot(300000, QCoreApplication.quit)
QCoreApplication.exec()

for row in results:
    print(row)
ok = len(results) == 2 and all(r[2] for r in results)
print("RÉSULTAT :", "OK" if ok else "ÉCHEC")
sys.exit(0 if ok else 1)

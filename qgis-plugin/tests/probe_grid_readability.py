"""Sonde manuelle sous le vrai QGIS : un carroyage au pas fin reste lisible (bogue 2 du backlog).

À lancer avec le Python de QGIS (pas par `unittest` : le nom ne commence pas par `test`), sous
`QT_QPA_PLATFORM=windows` pour avoir les vraies polices dans le PDF :

    "C:\\Program Files\\QGIS 3.44.15\\bin\\python-qgis-ltr.bat" qgis-plugin/tests/probe_grid_readability.py

Aucun noyau ni aucune donnée hors dépôt : un projet en mémoire en UTM 31N (EPSG:32631) d'environ
60 × 60 km (des blocs de polygones et des lignes, pour voir si la grille masque la carte). Quatre
exports par le geste `layout.export_pdf`, les grilles de la mise en page relevées juste avant
l'export :

1. quadrillage de 1 km : toutes les lignes au pas de 1 km, en trait fin ; étiquettes portées par
   une grille à 5 km seulement ; `warnings` le dit (« une ligne sur 5 ») ;
2. quadrillage de 10 km : une seule grille, étiquetée, trait par défaut de QGIS, aucun
   avertissement (la mise en page d'avant) ;
3. graticule de 0,01° : même règle, une grille étiquetée à un multiple de 0,01° ;
4. carroyage MGRS de 1 km : une seule grille, en trait fin, sans étiquette (règle d'avant au-delà
   de 60 lignes), et l'avertissement dit le trait allégé.

Les chemins des PDF sont imprimés ; une image PNG de chaque page est écrite à côté.
"""

import os
import sys
import tempfile
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "qgis-plugin", "cassini_qgis"))

from qgis.core import (  # noqa: E402
    QgsApplication,
    QgsCoordinateReferenceSystem,
    QgsFeature,
    QgsFillSymbol,
    QgsGeometry,
    QgsLayout,
    QgsLayoutExporter,
    QgsLayoutItemMap,
    QgsLayoutItemMapGrid,
    QgsLineSymbol,
    QgsProject,
    QgsSingleSymbolRenderer,
    QgsVectorLayer,
)
from qgis.PyQt.QtCore import QCoreApplication, QTimer  # noqa: E402

app = QgsApplication([], False)
QgsApplication.initQgis()
import layout_export  # noqa: E402

project = QgsProject.instance()
out_dir = tempfile.mkdtemp(prefix="cassini-carroyage-")
grids = []  # relevé des grilles de chaque mise en page au moment de l'export
results = []
alive = []  # gestes tenus en vie jusqu'à leur réponse


def _spy_export(self, *args, **kwargs):
    rows = []
    for item in self.layout().items():
        if isinstance(item, QgsLayoutItemMap):
            for g in item.grids().asList():
                rows.append({
                    "interval": (g.intervalX(), g.intervalY()),
                    "lines": g.style() != QgsLayoutItemMapGrid.GridStyle.FrameAnnotationsOnly,
                    "labels": g.annotationEnabled(),
                    "width": g.lineSymbol().width() if g.lineSymbol() else None,
                })
    grids.append(rows)
    result = _export_to_pdf(self, *args, **kwargs)
    if args and isinstance(args[0], str):
        self.renderPageToImage(0).save(args[0][:-4] + ".png")
    return result


_export_to_pdf = QgsLayoutExporter.exportToPdf
QgsLayoutExporter.exportToPdf = _spy_export


def _default_width():
    """Épaisseur du trait d'une grille neuve de QGIS (le trait d'avant, jamais changé)."""
    layout = QgsLayout(project)
    witness = QgsLayoutItemMapGrid("témoin", QgsLayoutItemMap(layout))
    return witness.lineSymbol().width()


DEFAULT_WIDTH = _default_width()


def build():
    """Projet UTM 31N de 60 × 60 km : blocs colorés et routes."""
    project.clear()
    project.setCrs(QgsCoordinateReferenceSystem("EPSG:32631"))
    x0, y0 = 480000, 4800000
    blocks = QgsVectorLayer("Polygon?crs=EPSG:32631", "occupation", "memory")
    features = []
    for k in range(36):
        x, y = x0 + (k % 6) * 10000 + 1000, y0 + (k // 6) * 10000 + 1000
        if (k + k // 6) % 2:
            continue
        f = QgsFeature(blocks.fields())
        f.setGeometry(QgsGeometry.fromWkt(
            "POLYGON((%d %d,%d %d,%d %d,%d %d,%d %d))"
            % (x, y, x + 8000, y, x + 8000, y + 8000, x, y + 8000, x, y)))
        features.append(f)
    blocks.dataProvider().addFeatures(features)
    blocks.setRenderer(QgsSingleSymbolRenderer(QgsFillSymbol.createSimple(
        {"color": "120,190,110,255", "outline_color": "60,120,50,255"})))
    project.addMapLayer(blocks)
    roads = QgsVectorLayer("LineString?crs=EPSG:32631", "routes", "memory")
    features = []
    for k in range(5):
        f = QgsFeature(roads.fields())
        f.setGeometry(QgsGeometry.fromWkt("LINESTRING(%d %d,%d %d)" % (
            x0, y0 + 5000 + k * 12000, x0 + 60000, y0 + 15000 + k * 9000)))
        features.append(f)
    roads.dataProvider().addFeatures(features)
    roads.setRenderer(QgsSingleSymbolRenderer(QgsLineSymbol.createSimple(
        {"line_color": "200,40,40,255", "line_width": "0.8"})))
    project.addMapLayer(roads)


def check_fine(rows, result):
    faults = []
    lines = [r for r in rows if r["lines"]]
    labelled = [r for r in rows if r["labels"]]
    if len(lines) != 1 or lines[0]["interval"] != (1000.0, 1000.0):
        faults.append("lignes au pas de 1 km attendues : %s" % rows)
    elif lines[0]["width"] is None or lines[0]["width"] >= DEFAULT_WIDTH:
        faults.append("trait non allégé : %s" % lines[0]["width"])
    if len(labelled) != 1 or labelled[0]["interval"] != (5000.0, 5000.0):
        faults.append("étiquettes tous les 5 km attendues : %s" % rows)
    warnings = result.get("warnings", [])
    if not any("une ligne sur 5" in w for w in warnings):
        faults.append("avertissement absent : %s" % warnings)
    return faults


def check_reasonable(rows, result):
    faults = []
    if len(rows) != 1:
        faults.append("une seule grille attendue : %s" % rows)
    else:
        row = rows[0]
        if row["interval"] != (10000.0, 10000.0) or not row["lines"] or not row["labels"]:
            faults.append("grille d'avant attendue : %s" % row)
        if row["width"] != DEFAULT_WIDTH:
            faults.append("trait changé : %s au lieu de %s" % (row["width"], DEFAULT_WIDTH))
    if result.get("warnings"):
        faults.append("avertissement inattendu : %s" % result["warnings"])
    return faults


def check_degrees(rows, result):
    faults = []
    labelled = [r for r in rows if r["labels"]]
    lines = [r for r in rows if r["lines"]]
    if len(lines) != 1 or abs(lines[0]["interval"][0] - 0.01) > 1e-12:
        faults.append("lignes au pas de 0,01° attendues : %s" % rows)
    if len(labelled) != 1:
        faults.append("une grille étiquetée attendue : %s" % rows)
    else:
        step = labelled[0]["interval"][0] / 0.01
        if step < 2 or abs(step - round(step)) > 1e-6:
            faults.append("étiquettes à un multiple de 0,01° attendues : %s" % labelled[0])
    if not result.get("warnings"):
        faults.append("avertissement absent")
    return faults


def check_mgrs(rows, result):
    faults = []
    if len(rows) != 1 or rows[0]["interval"] != (1000.0, 1000.0) or not rows[0]["lines"]:
        faults.append("une seule grille au pas de 1 km attendue : %s" % rows)
    else:
        if rows[0]["labels"]:
            faults.append("étiquettes MGRS au-delà de 60 lignes")
        if rows[0]["width"] is None or rows[0]["width"] >= DEFAULT_WIDTH:
            faults.append("trait non allégé : %s" % rows[0]["width"])
    warnings = result.get("warnings", [])
    if not any("trait est allégé" in w and "une ligne sur" not in w for w in warnings):
        faults.append("avertissement attendu : %s" % warnings)
    return faults


CASES = [
    ("pas-1-km", {"kind": "projected", "epsg": 32631, "interval": {"value": 1, "unit": "km"}}, check_fine),
    ("pas-10-km", {"kind": "projected", "epsg": 32631, "interval": {"value": 10, "unit": "km"}}, check_reasonable),
    ("graticule-0-01", {"kind": "degrees", "interval": {"value": 0.01, "unit": "deg"}}, check_degrees),
    ("mgrs-1-km", {"kind": "mgrs", "epsg": 32631, "squares": ["31T DJ"],
                   "interval": {"value": 1, "unit": "km"}}, check_mgrs),
]


def run(index):
    if index >= len(CASES):
        QCoreApplication.quit()
        return
    label, grid, checker = CASES[index]
    build()
    out = os.path.join(out_dir, "%s.pdf" % label)
    gesture = layout_export.LayoutExportGesture()
    alive.append(gesture)
    before = len(grids)

    def done(result=None, error=None):
        try:
            if error is not None:
                results.append((label, "%s : %s" % (error.code, error.message), False))
            elif len(grids) == before:
                results.append((label, "aucun export relevé", False))
            else:
                faults = checker(grids[-1], result)
                results.append((label, faults or "ok", not faults))
                print("PDF %s : %s" % (label, out))
                print("  grilles : %s" % grids[-1])
                print("  avertissements : %s" % result.get("warnings"))
        except Exception:
            traceback.print_exc(file=sys.stdout)
            results.append((label, "exception", False))
        QTimer.singleShot(0, lambda: run(index + 1))

    try:
        gesture.start({"title": "Carte", "out": out, "grid": grid}, done)
    except Exception:
        traceback.print_exc(file=sys.stdout)
        results.append((label, "exception au lancement", False))
        QTimer.singleShot(0, lambda: run(index + 1))


QTimer.singleShot(0, lambda: run(0))
QTimer.singleShot(300000, QCoreApplication.quit)
QCoreApplication.exec()

for row in results:
    print(row)
ok = len(results) == len(CASES) and all(r[2] for r in results)
print("RÉSULTAT :", "OK" if ok else "ÉCHEC")
sys.exit(0 if ok else 1)

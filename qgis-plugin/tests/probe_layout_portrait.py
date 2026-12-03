"""Sonde manuelle sous le vrai QGIS : en portrait, la carte occupe l'essentiel de la page (bogue 5
du backlog), et le paysage garde sa mise en page.

À lancer avec le Python de QGIS (pas par `unittest` : le nom ne commence pas par `test`), sous
`QT_QPA_PLATFORM=windows` pour avoir les vraies polices dans le PDF :

    "C:\\Program Files\\QGIS 3.44.15\\bin\\python-qgis-ltr.bat" qgis-plugin/tests/probe_layout_portrait.py [dossier]

Aucun noyau ni aucune donnée hors dépôt : un projet en mémoire en Lambert-93 (EPSG:2154) d'emprise
carrée (10 × 10 km : des blocs de polygones, des routes, des points). Cinq exports par le
geste `layout.export_pdf`, les éléments de la mise en page relevés juste avant l'export :

1. A4 portrait : la carte, regardée sur l'emprise des données qu'elle montre, couvre au moins 45 %
   de la page ; la légende et la barre d'échelle sont sous la carte ; aucun élément ne déborde de
   la page ni n'en chevauche un autre ; la légende finit au-dessus des sources ;
2. A3 portrait : les mêmes contrôles ;
3. A4 portrait avec un quadrillage Lambert-93 de 1 km : les mêmes contrôles ;
4. A4 paysage : carte, légende, barre d'échelle et flèche du nord aux places d'avant
   (carte 10, 22, 200 × 160 mm ; légende en x = 215 ; barre en y = 185 ; flèche en 193, 24) ;
5. A3 paysage : les places d'avant, en proportion de la page (× 420 / 297, × 297 / 210).

Les PDF sont écrits dans `dossier` (sinon un dossier temporaire) ; leurs chemins sont imprimés.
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
    QgsLayoutExporter,
    QgsLayoutItemLabel,
    QgsLayoutItemLegend,
    QgsLayoutItemMap,
    QgsLayoutItemPicture,
    QgsLayoutItemScaleBar,
    QgsLineSymbol,
    QgsMarkerSymbol,
    QgsProject,
    QgsRectangle,
    QgsSingleSymbolRenderer,
    QgsVectorLayer,
)
from qgis.PyQt.QtCore import QCoreApplication, QTimer  # noqa: E402

app = QgsApplication([], False)
QgsApplication.initQgis()
import layout_export  # noqa: E402

project = QgsProject.instance()
out_dir = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="cassini-portrait-")
os.makedirs(out_dir, exist_ok=True)
DATA = (650000.0, 6860000.0, 660000.0, 6870000.0)  # emprise des données, 10 × 10 km
pages = []  # relevé de chaque mise en page au moment de l'export
results = []
alive = []  # gestes tenus en vie jusqu'à leur réponse


def _rect(item):
    pos, size = item.positionWithUnits(), item.sizeWithUnits()
    return (pos.x(), pos.y(), size.width(), size.height())


def _spy_export(self, *args, **kwargs):
    # La légende est redimensionnée au dessin : les places se relèvent après l'export.
    result = _export_to_pdf(self, *args, **kwargs)
    layout = self.layout()
    size = layout.pageCollection().page(0).pageSize()
    row = {"page": (size.width(), size.height()), "labels": []}
    for item in layout.items():
        if isinstance(item, QgsLayoutItemMap):
            if item.hasBackground():  # la carte des couches ; celle du carroyage n'a pas de fond
                extent = item.extent()
                row["map"] = _rect(item)
                row["extent"] = (extent.xMinimum(), extent.yMinimum(), extent.xMaximum(), extent.yMaximum())
        elif isinstance(item, QgsLayoutItemLegend):
            row["legend"] = _rect(item)
        elif isinstance(item, QgsLayoutItemScaleBar):
            row["scalebar"] = _rect(item)
        elif isinstance(item, QgsLayoutItemPicture):
            row["arrow"] = _rect(item)
        elif isinstance(item, QgsLayoutItemLabel):
            row["labels"].append((item.text(), _rect(item)))
    pages.append(row)
    return result


_export_to_pdf = QgsLayoutExporter.exportToPdf
QgsLayoutExporter.exportToPdf = _spy_export


def build():
    """Projet Lambert-93 de 10 × 10 km : blocs colorés, routes, quelques points."""
    project.clear()
    project.setCrs(QgsCoordinateReferenceSystem("EPSG:2154"))
    x0, y0, x1, y1 = DATA
    blocks = QgsVectorLayer("Polygon?crs=EPSG:2154", "occupation du sol", "memory")
    features = []
    for k in range(30):
        x, y = x0 + (k % 6) * 1666 + 150, y0 + (k // 6) * 2000 + 250
        if (k + k // 6) % 2:
            continue
        f = QgsFeature(blocks.fields())
        f.setGeometry(QgsGeometry.fromWkt(
            "POLYGON((%d %d,%d %d,%d %d,%d %d,%d %d))"
            % (x, y, x + 1350, y, x + 1350, y + 1500, x, y + 1500, x, y)))
        features.append(f)
    # Deux coins opposés touchent l'emprise : le cadrage suit `DATA`.
    for wkt in ("POLYGON((%d %d,%d %d,%d %d,%d %d))" % (x0, y0, x0 + 300, y0, x0, y0 + 300, x0, y0),
                "POLYGON((%d %d,%d %d,%d %d,%d %d))" % (x1, y1, x1 - 300, y1, x1, y1 - 300, x1, y1)):
        f = QgsFeature(blocks.fields())
        f.setGeometry(QgsGeometry.fromWkt(wkt))
        features.append(f)
    blocks.dataProvider().addFeatures(features)
    blocks.setRenderer(QgsSingleSymbolRenderer(QgsFillSymbol.createSimple(
        {"color": "120,190,110,255", "outline_color": "60,120,50,255"})))
    project.addMapLayer(blocks)
    roads = QgsVectorLayer("LineString?crs=EPSG:2154", "routes", "memory")
    features = []
    for k in range(4):
        f = QgsFeature(roads.fields())
        f.setGeometry(QgsGeometry.fromWkt("LINESTRING(%d %d,%d %d)" % (
            x0 + 200, y0 + 800 + k * 2400, x1 - 200, y0 + 1800 + k * 2000)))
        features.append(f)
    roads.dataProvider().addFeatures(features)
    roads.setRenderer(QgsSingleSymbolRenderer(QgsLineSymbol.createSimple(
        {"line_color": "200,40,40,255", "line_width": "0.8"})))
    project.addMapLayer(roads)
    stops = QgsVectorLayer("Point?crs=EPSG:2154", "arrêts", "memory")
    features = []
    for k in range(9):
        f = QgsFeature(stops.fields())
        f.setGeometry(QgsGeometry.fromWkt("POINT(%d %d)" % (x0 + 1000 + (k % 3) * 4000, y0 + 1000 + (k // 3) * 4000)))
        features.append(f)
    stops.dataProvider().addFeatures(features)
    stops.setRenderer(QgsSingleSymbolRenderer(QgsMarkerSymbol.createSimple(
        {"color": "30,60,200,255", "size": "3"})))
    project.addMapLayer(stops)


def _bottom(r):
    return r[1] + r[3]


def _overlap(a, b):
    return (min(a[0] + a[2], b[0] + b[2]) - max(a[0], b[0]) > 0.5
            and min(_bottom(a), _bottom(b)) - max(a[1], b[1]) > 0.5)


def data_share(row):
    """Part de la page couverte par les données sur la carte (emprise des données ∩ cadre)."""
    xmin, ymin, xmax, ymax = row["extent"]
    shown = QgsRectangle(xmin, ymin, xmax, ymax).intersect(QgsRectangle(*DATA))
    if shown.isEmpty():
        return 0.0
    frame = row["map"]
    covered = shown.width() * shown.height() / ((xmax - xmin) * (ymax - ymin)) * frame[2] * frame[3]
    return covered / (row["page"][0] * row["page"][1])


def check_portrait(row):
    faults = []
    w, h = row["page"]
    if w >= h:
        faults.append("page non portrait : %s" % (row["page"],))
    share = data_share(row)
    if share < 0.45:
        faults.append("la carte des données ne couvre que %.0f %% de la page" % (share * 100))
    carte = row["map"]
    for key in ("legend", "scalebar"):
        if row[key][1] < _bottom(carte) - 0.5:
            faults.append("%s pas sous la carte : %s, carte %s" % (key, row[key], carte))
    boxes = [("carte", carte), ("légende", row["legend"]), ("échelle", row["scalebar"])]
    boxes += [("texte « %s »" % text[:20], r) for text, r in row["labels"]]
    for name, r in boxes + [("flèche", row["arrow"])]:
        if r[0] < -0.5 or r[1] < -0.5 or r[0] + r[2] > w + 0.5 or _bottom(r) > h + 0.5:
            faults.append("%s hors de la page : %s" % (name, r))
    for i, (na, a) in enumerate(boxes):
        for nb, b in boxes[i + 1:]:
            if _overlap(a, b):
                faults.append("%s chevauche %s : %s, %s" % (na, nb, a, b))
    sources = max(row["labels"], key=lambda t: t[1][1])[1]
    if _bottom(row["legend"]) > sources[1] + 0.5:
        faults.append("la légende descend sur les sources : %s, %s" % (row["legend"], sources))
    print("  part de la page couverte par les données : %.0f %%" % (share * 100))
    return faults


def _close(a, b):
    return all(abs(u - v) <= 0.05 for u, v in zip(a, b))


def check_landscape(factor):
    fx, fy = factor

    def check(row):
        faults = []
        want = {
            "map": (10 * fx, 22 * fy, 200 * fx, 160 * fy),
            "scalebar": (10 * fx, 185 * fy, 80 * fx, 12 * fy),
            "arrow": (193 * fx, 24 * fy, 15 * fx, 15 * fy),
        }
        for key, rect in want.items():
            if not _close(row[key], rect):
                faults.append("%s déplacée : %s au lieu de %s" % (key, row[key], rect))
        if not _close(row["legend"][:2], (215 * fx, 22 * fy)):
            faults.append("légende déplacée : %s" % (row["legend"],))
        if row["legend"][2] > 72 * fx + 0.05:
            faults.append("légende plus large que sa colonne : %s" % (row["legend"],))
        print("  part de la page couverte par les données : %.0f %%" % (data_share(row) * 100))
        return faults

    return check


GRID = {"kind": "projected", "epsg": 2154, "interval": {"value": 1, "unit": "km"}}
CASES = [
    ("a4-portrait", {"page_size": "a4", "orientation": "portrait"}, check_portrait),
    ("a3-portrait", {"page_size": "a3", "orientation": "portrait"}, check_portrait),
    ("a4-portrait-carroyage", {"page_size": "a4", "orientation": "portrait", "grid": GRID}, check_portrait),
    ("a4-paysage", {}, check_landscape((1.0, 1.0))),
    ("a3-paysage", {"page_size": "a3"}, check_landscape((420.0 / 297.0, 297.0 / 210.0))),
]


def run(index):
    if index >= len(CASES):
        QCoreApplication.quit()
        return
    label, extra, checker = CASES[index]
    build()
    out = os.path.join(out_dir, "%s.pdf" % label)
    gesture = layout_export.LayoutExportGesture()
    alive.append(gesture)
    before = len(pages)

    def done(result=None, error=None):
        try:
            print("PDF %s : %s" % (label, out))
            if error is not None:
                results.append((label, "%s : %s" % (error.code, error.message), False))
            elif len(pages) == before:
                results.append((label, "aucun export relevé", False))
            else:
                row = pages[-1]
                for key in ("map", "legend", "scalebar", "arrow"):
                    print("  %s : %s" % (key, tuple(round(v, 1) for v in row[key])))
                faults = checker(row)
                results.append((label, faults or "ok", not faults))
        except Exception:
            traceback.print_exc(file=sys.stdout)
            results.append((label, "exception", False))
        QTimer.singleShot(0, lambda: run(index + 1))

    try:
        gesture.start(dict({"title": "Occupation du sol et dessertes", "out": out}, **extra), done)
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

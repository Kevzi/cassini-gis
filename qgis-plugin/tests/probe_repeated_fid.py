r"""Sonde manuelle sous le vrai QGIS : bogue 21, `fid` répété entre deux étapes d'une chaîne.

À lancer avec le Python de QGIS (pas par `unittest` : le nom ne commence pas par `test`) :

    "C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat" qgis-plugin/tests/probe_repeated_fid.py

Avec `--sans-correction`, la sonde remplace `drop_repeated_fid` par une méthode qui ne fait rien : elle
montre l'échec d'avant la correction (« UNIQUE constraint failed: fid », `analysis.failed`) au lieu de
l'attendu.

Jeu synthétique écrit en GeoPackage dans un dossier temporaire (Lambert-93, et une copie en WGS84) :
deux lignes qui se croisent, H de (X, Y) à (X+200, Y) et V de (X+50, Y-100) à (X+50, Y+100), et deux
zones accolées, A de X-10 à X+100 et B de X+100 à X+210. Attendu à la main :

- `network.prepare` : la découpe donne quatre tronçons, `fid` 1, 1, 2, 2 ; le GeoPackage final s'écrit,
  4 entités, en Lambert-93 comme en WGS84 (avec `work_epsg`, retour au système de la couche).
- `analysis.intersect` des lignes avec les zones (contrôle de non-régression, la correction n'y joue
  pas) : chaîne d'une seule étape, que `_advance` ne traverse jamais ; `native:intersection` écrit
  directement le GeoPackage final. H coupée en deux (A et B), V entière dans A, soit 3 entités, dont
  deux de `fid` 1.
- `analysis.buffer` d'une couche en WGS84 avec `work_epsg` : la reprojection intermédiaire garde des
  `fid` uniques, le champ n'est pas retiré.
- Les couches de l'utilisateur ne sont jamais touchées.
"""

import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "qgis-plugin", "cassini_qgis"))

from qgis.analysis import QgsNativeAlgorithms  # noqa: E402
from qgis.core import (  # noqa: E402
    QgsApplication,
    QgsCoordinateReferenceSystem,
    QgsCoordinateTransform,
    QgsCoordinateTransformContext,
    QgsFeature,
    QgsField,
    QgsGeometry,
    QgsPointXY,
    QgsProject,
    QgsVectorFileWriter,
    QgsVectorLayer,
)
from qgis.PyQt.QtCore import QCoreApplication, QTimer, QVariant  # noqa: E402

app = QgsApplication([], False)
QgsApplication.initQgis()
QgsApplication.processingRegistry().addProvider(QgsNativeAlgorithms())
import analysis  # noqa: E402

WITHOUT_FIX = "--sans-correction" in sys.argv
failures = []


def expect(label, condition):
    if not condition:
        failures.append(label)
        print("ECHEC :", label)


class RecordingBackend(analysis.QgisBackend):
    """Le vrai fond, qui note pour chaque couche intermédiaire ses champs et si `fid` a été retiré."""

    def __init__(self):
        self.seen = []

    def drop_repeated_fid(self, layer):
        names = list(layer.fields().names())
        dropped = False if WITHOUT_FIX else analysis.QgisBackend.drop_repeated_fid(self, layer)
        self.seen.append((names, dropped, list(layer.fields().names())))
        return dropped


X, Y = 652000.0, 6850000.0
LINES = [("H", ((X, Y), (X + 200.0, Y))), ("V", ((X + 50.0, Y - 100.0), (X + 50.0, Y + 100.0)))]
ZONES = [("A", X - 10.0, X + 100.0), ("B", X + 100.0, X + 210.0)]
work = tempfile.mkdtemp()
to_wgs = QgsCoordinateTransform(
    QgsCoordinateReferenceSystem("EPSG:2154"), QgsCoordinateReferenceSystem("EPSG:4326"), QgsProject.instance()
)


def gpkg(name, kind, crs, geometries):
    """Écrit les géométries en GeoPackage (la colonne `fid` y est créée) et rend la couche relue."""
    memory = QgsVectorLayer("%s?crs=%s" % (kind, crs), name, "memory")
    memory.dataProvider().addAttributes([QgsField("nom", QVariant.String)])
    memory.updateFields()
    features = []
    for label, geometry in geometries:
        f = QgsFeature(memory.fields())
        f.setGeometry(geometry)
        f["nom"] = label
        features.append(f)
    memory.dataProvider().addFeatures(features)
    path = os.path.join(work, name + ".gpkg")
    options = QgsVectorFileWriter.SaveVectorOptions()
    options.driverName = "GPKG"
    error = QgsVectorFileWriter.writeAsVectorFormatV3(memory, path, QgsCoordinateTransformContext(), options)
    assert error[0] == QgsVectorFileWriter.WriterError.NoError, error
    layer = QgsVectorLayer(path, name, "ogr")
    assert layer.isValid(), path
    QgsProject.instance().addMapLayer(layer)
    return layer


def line(a, b):
    return QgsGeometry.fromPolylineXY([QgsPointXY(*a), QgsPointXY(*b)])


def wgs(geometry):
    g = QgsGeometry(geometry)
    g.transform(to_wgs)
    return g


network = gpkg("reseau", "LineString", "EPSG:2154", [(n, line(*s)) for n, s in LINES])
network_wgs = gpkg("reseau-wgs", "LineString", "EPSG:4326", [(n, wgs(line(*s))) for n, s in LINES])
zones = gpkg(
    "zones",
    "Polygon",
    "EPSG:2154",
    [
        (n, QgsGeometry.fromPolygonXY([[QgsPointXY(a, Y - 200.0), QgsPointXY(b, Y - 200.0), QgsPointXY(b, Y + 200.0),
                                         QgsPointXY(a, Y + 200.0), QgsPointXY(a, Y - 200.0)]]))
        for n, a, b in ZONES
    ],
)
for layer in (network, network_wgs, zones):
    expect("%s : champ fid lu du GeoPackage" % layer.name(), "fid" in layer.fields().names())
before = {l.id(): (l.featureCount(), list(l.fields().names())) for l in (network, network_wgs, zones)}

ONE_M = {"value": 1.0, "unit": "m"}
steps = [
    ("network.prepare, GeoPackage en Lambert-93", "network.prepare", {"layer_id": network.id(), "tolerance": ONE_M}, 4,
     "drop"),
    ("network.prepare, GeoPackage en WGS84 avec retour", "network.prepare",
     {"layer_id": network_wgs.id(), "tolerance": ONE_M, "work_epsg": 2154}, 4, "drop"),
    ("non-régression : analysis.intersect en une étape, GeoPackage en Lambert-93", "analysis.intersect",
     {"layer_id": network.id(), "overlay_layer_id": zones.id()}, 3, None),
    ("non-régression : analysis.intersect en une étape, GeoPackage en WGS84", "analysis.intersect",
     {"layer_id": network_wgs.id(), "overlay_layer_id": zones.id()}, 3, None),
    ("analysis.buffer en WGS84 : fid uniques gardés", "analysis.buffer",
     {"layer_id": network_wgs.id(), "distance": {"value": 10, "unit": "m"}, "work_epsg": 2154}, 2, "keep"),
]

rows = []
state = {"i": 0}
out_dir = tempfile.mkdtemp()


def next_step():
    i = state["i"]
    if i >= len(steps):
        QCoreApplication.quit()
        return
    label, command, params, count, fid_rule = steps[i]
    p = dict(params, out=os.path.join(out_dir, "%d-%s.gpkg" % (i + 1, command)))
    backend = RecordingBackend()

    def done(result=None, error=None):
        loaded = QgsProject.instance().mapLayer(result["layer_id"]) if error is None else None
        ok = error is None and loaded is not None and loaded.isValid() and result["feature_count"] == count
        repeated = [s for s in backend.seen if "fid" in s[0]]
        if fid_rule == "drop":
            # Au moins une couche intermédiaire avait un fid répété, retiré avant l'étape suivante.
            ok = ok and any(dropped and "fid" not in after for _, dropped, after in repeated)
        elif fid_rule == "keep":
            ok = ok and repeated and all(not dropped and "fid" in after for _, dropped, after in repeated)
        detail = error.code + " : " + error.message if error is not None else {
            "feature_count": result["feature_count"], "crs": result["crs"]}
        rows.append((label, detail, [(d, "fid" in a) for _, d, a in backend.seen], ok))
        state["i"] += 1
        QTimer.singleShot(0, guarded)

    state["gesture"] = analysis.ProcessingGesture(analysis.ALGORITHMS[command], backend)
    state["gesture"].start(p, done)


def guarded():
    import traceback

    try:
        next_step()
    except Exception:
        traceback.print_exc()
        sys.stdout.flush()
        QCoreApplication.quit()


QTimer.singleShot(0, guarded)
QTimer.singleShot(180000, QCoreApplication.quit)
QCoreApplication.exec()

for layer in (network, network_wgs, zones):
    expect("%s intacte" % layer.name(), (layer.featureCount(), list(layer.fields().names())) == before[layer.id()])
print("MODE", "sans correction" if WITHOUT_FIX else "avec correction")
for row in rows:
    print(row)
ok = len(rows) == len(steps) and all(r[3] for r in rows) and not failures
print("RÉSULTAT :", "OK" if ok else "ÉCHEC")
sys.exit(0 if ok else 1)

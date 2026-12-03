"""Sonde manuelle sous le vrai QGIS : une couche de polygones ajoutée ne masque pas la carte (bogue 3
du backlog).

À lancer avec le Python de QGIS (pas par `unittest` : le nom ne commence pas par `test`) :

    "C:\\Program Files\\QGIS 3.44.15\\bin\\python-qgis-ltr.bat" qgis-plugin/tests/probe_layer_add_surface.py

Aucun noyau ni aucune donnée hors dépôt : le MNT de test `fixtures/mnt-colline-2154.tif` (l'image),
les routes `fixtures/reseau-grille-2154.geojson` et les points `fixtures/points-2154.geojson`
(étiquetés), tous ouverts par le vrai geste `layer.add` ; puis `limites.gpkg`, un GeoPackage de
polygones couvrant toute l'emprise, écrit en temporaire. Contrôles :

1. reproduction : l'arbre est points, routes, limites, MNT ; le remplissage des limites est à
   l'opacité de `SOFT_FILL_ALPHA`, son contour opaque, de la même teinte ; le résultat du geste
   garde ses six champs ; le PDF exporté par le vrai geste `layout.export_pdf` est écrit, avec
   une image PNG de la page à côté, à regarder ;
2. surface dans un groupe : un groupe tient les routes puis le MNT ; les limites s'y posent
   entre les deux ;
3. projet sans surface : les limites vont en bas, sous les points ;
4. style du fichier : un GeoPackage qui porte son style par défaut le garde (couleur et
   remplissage opaque), et se range quand même avec les surfaces ;
5. couche décochée : une surface décochée au-dessus des routes ne fait pas monter les limites
   au-dessus des routes ;
6. symbole par défaut en dégradé (réglé dans le style du projet) : l'ajout réussit, tout le
   symbole passe à l'opacité de `SOFT_FILL_ALPHA`.
"""

import os
import sys
import tempfile
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "qgis-plugin", "cassini_qgis"))
FIXTURES = os.path.join(ROOT, "fixtures")
DEM = os.path.join(FIXTURES, "mnt-colline-2154.tif")
ROADS = os.path.join(FIXTURES, "reseau-grille-2154.geojson")
POINTS = os.path.join(FIXTURES, "points-2154.geojson")

from qgis.core import (  # noqa: E402
    Qgis,
    QgsApplication,
    QgsCoordinateReferenceSystem,
    QgsCoordinateTransformContext,
    QgsFeature,
    QgsFillSymbol,
    QgsGradientFillSymbolLayer,
    QgsGeometry,
    QgsLayoutExporter,
    QgsPalLayerSettings,
    QgsProject,
    QgsVectorFileWriter,
    QgsVectorLayer,
    QgsVectorLayerSimpleLabeling,
)
from qgis.PyQt.QtCore import QCoreApplication, QTimer  # noqa: E402
from qgis.PyQt.QtGui import QColor  # noqa: E402

app = QgsApplication([], False)
QgsApplication.initQgis()
import layer_add  # noqa: E402
import layout_export  # noqa: E402

project = QgsProject.instance()
out_dir = tempfile.mkdtemp(prefix="cassini-surface-")
results = []
keep = []  # un geste gardé seulement dans une variable locale serait ramassé avant sa réponse


def _spy_export(self, *args, **kwargs):
    result = _export_to_pdf(self, *args, **kwargs)
    if args and isinstance(args[0], str):
        self.renderPageToImage(0).save(args[0][:-4] + ".png")
    return result


_export_to_pdf = QgsLayoutExporter.exportToPdf
QgsLayoutExporter.exportToPdf = _spy_export


def write_limits(name, styled_color=None):
    """GeoPackage de deux polygones couvrant l'emprise ; s'il est stylé, il porte son style par
    défaut (couleur `styled_color`, remplissage opaque)."""
    path = os.path.join(out_dir, name)
    src = QgsVectorLayer("Polygon?crs=EPSG:2154&field=nom:string", "limites", "memory")
    features = []
    for nom, x0, x1 in (("Ouest", 651900, 652500), ("Est", 652500, 653100)):
        f = QgsFeature(src.fields())
        f.setGeometry(QgsGeometry.fromWkt(
            "POLYGON((%d 6849900,%d 6849900,%d 6851100,%d 6851100,%d 6849900))" % (x0, x1, x1, x0, x0)))
        f.setAttributes([nom])
        features.append(f)
    src.dataProvider().addFeatures(features)
    options = QgsVectorFileWriter.SaveVectorOptions()
    options.driverName = "GPKG"
    error = QgsVectorFileWriter.writeAsVectorFormatV3(src, path, QgsCoordinateTransformContext(), options)
    assert error[0] == QgsVectorFileWriter.NoError, error
    if styled_color is not None:
        styled = QgsVectorLayer(path, "limites", "ogr")
        styled.renderer().symbol().setColor(QColor(styled_color))
        styled.saveStyleToDatabaseV2("cassini-sonde", "", True, "")
        del styled
    return path


def add(params):
    """Ajoute par le vrai geste, de façon synchrone (l'ordonnanceur est appelé tout de suite)."""
    calls = []
    gesture = layer_add.LayerAddGesture(schedule=lambda fn: fn())
    gesture.start(params, lambda result=None, error=None: calls.append((result, error)))
    assert len(calls) == 1 and calls[0][1] is None, calls
    return calls[0][0]


def tree():
    return [node.name() for node in project.layerTreeRoot().findLayers()]


def fill_and_stroke(layer_id):
    symbol_layer = project.mapLayer(layer_id).renderer().symbol().symbolLayer(0)
    return symbol_layer.fillColor(), symbol_layer.strokeColor()


def reset():
    project.clear()
    project.setCrs(QgsCoordinateReferenceSystem("EPSG:2154"))


def case_reproduction(then):
    reset()
    add({"raster": DEM})
    add({"path": ROADS})
    points = project.mapLayer(add({"path": POINTS})["layer_id"])
    labels = QgsPalLayerSettings()
    labels.fieldName = "rank"
    labels.enabled = True
    points.setLabeling(QgsVectorLayerSimpleLabeling(labels))
    points.setLabelsEnabled(True)
    limits = add({"path": write_limits("limites.gpkg")})
    faults = []
    want = ["points-2154", "reseau-grille-2154", "limites", "mnt-colline-2154"]
    if tree() != want:
        faults.append("ordre %s, attendu %s" % (tree(), want))
    if sorted(limits) != ["kind", "layer_id", "name", "project_crs", "reprojected", "source_crs"]:
        faults.append("résultat changé : %s" % sorted(limits))
    fill, stroke = fill_and_stroke(limits["layer_id"])
    if fill.alpha() != layer_add.SOFT_FILL_ALPHA or stroke.alpha() != 255 or fill.rgb() != stroke.rgb():
        faults.append("style : remplissage %s alpha %d, contour %s alpha %d"
                      % (fill.name(), fill.alpha(), stroke.name(), stroke.alpha()))
    print("Reproduction : arbre %s ; remplissage %s alpha %d ; contour alpha %d"
          % (tree(), fill.name(), fill.alpha(), stroke.alpha()))
    out = os.path.join(out_dir, "limites.pdf")
    gesture = layout_export.LayoutExportGesture()
    keep.append(gesture)

    def done(result=None, error=None):
        try:
            if error is not None:
                faults.append("export refusé : %s" % error.code)
            elif not os.path.isfile(out):
                faults.append("PDF absent")
            else:
                print("PDF : %s" % out)
            results.append(("reproduction", faults or "ok", not faults))
        except Exception:
            traceback.print_exc()
            results.append(("reproduction", "exception", False))
        QTimer.singleShot(0, then)

    gesture.start({"title": "Limites", "out": out}, done)


def case_group():
    reset()
    add({"raster": DEM})
    add({"path": ROADS})
    root = project.layerTreeRoot()
    group = root.addGroup("Fond")
    for node in list(root.findLayers()):
        group.addChildNode(node.clone())
        node.parent().removeChildNode(node)
    add({"path": write_limits("limites-groupe.gpkg")})
    inside = [n.name() for n in group.children()]
    want = ["reseau-grille-2154", "limites-groupe", "mnt-colline-2154"]
    results.append(("groupe", "ok" if inside == want else "groupe %s, attendu %s" % (inside, want), inside == want))


def case_no_surface():
    reset()
    add({"path": POINTS})
    add({"path": write_limits("limites-seules.gpkg")})
    want = ["points-2154", "limites-seules"]
    results.append(("sans surface", "ok" if tree() == want else "ordre %s" % tree(), tree() == want))


def case_own_style():
    reset()
    add({"raster": DEM})
    add({"path": POINTS})
    limits = add({"path": write_limits("limites-stylees.gpkg", "#123456")})
    fill, _ = fill_and_stroke(limits["layer_id"])
    want = ["points-2154", "limites-stylees", "mnt-colline-2154"]
    ok = fill.name() == "#123456" and fill.alpha() == 255 and tree() == want
    results.append(("style du fichier", "ok" if ok else "remplissage %s alpha %d, ordre %s"
                    % (fill.name(), fill.alpha(), tree()), ok))


def case_hidden():
    reset()
    add({"raster": DEM})
    add({"path": ROADS})
    hidden = QgsVectorLayer("Polygon?crs=EPSG:2154", "surface-cachee", "memory")
    project.addMapLayer(hidden)  # en tête, au-dessus des routes
    project.layerTreeRoot().findLayer(hidden.id()).setItemVisibilityChecked(False)
    add({"path": write_limits("limites-sous-cachee.gpkg")})
    want = ["surface-cachee", "reseau-grille-2154", "limites-sous-cachee", "mnt-colline-2154"]
    results.append(("couche décochée", "ok" if tree() == want else "ordre %s" % tree(), tree() == want))


def case_gradient_default():
    reset()
    gradient = QgsFillSymbol([QgsGradientFillSymbolLayer()])
    project.styleSettings().setDefaultSymbol(Qgis.SymbolType.Fill, gradient)
    try:
        limits = add({"path": write_limits("limites-degrade.gpkg")})
        symbol = project.mapLayer(limits["layer_id"]).renderer().symbol()
        kind = type(symbol.symbolLayer(0)).__name__
        ok = kind == "QgsGradientFillSymbolLayer" and abs(symbol.opacity() - layer_add.SOFT_FILL_ALPHA / 255) < 1e-6
        results.append(("dégradé par défaut", "ok" if ok else "%s opacité %.2f" % (kind, symbol.opacity()), ok))
    finally:
        project.styleSettings().setDefaultSymbol(Qgis.SymbolType.Fill, None)


def rest():
    for case in (case_group, case_no_surface, case_own_style, case_hidden, case_gradient_default):
        try:
            case()
        except Exception:
            traceback.print_exc()
            results.append((case.__name__, "exception", False))
    QCoreApplication.quit()


QTimer.singleShot(0, lambda: case_reproduction(rest))
QTimer.singleShot(300000, QCoreApplication.quit)
QCoreApplication.exec()

for row in results:
    print(row)
ok = len(results) == 6 and all(r[2] for r in results)
print("RÉSULTAT :", "OK" if ok else "ÉCHEC")
sys.exit(0 if ok else 1)

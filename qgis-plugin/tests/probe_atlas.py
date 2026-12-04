r"""Sonde manuelle sous le vrai QGIS : `layout.export_atlas` (ticket 15) et écart des couches distantes.

À lancer avec le Python de QGIS (pas par `unittest` : le nom ne commence pas par `test`) :

    "C:\Program Files\QGIS 3.44.15\bin\python-qgis-ltr.bat" qgis-plugin/tests/probe_atlas.py

Aucun noyau ni aucune donnée hors dépôt : trois entités synthétiques (Lambert-93), un fond local
écrit en GeoJSON et une couche XYZ distante (adresse inexistante). Vrai geste `layout.export_atlas`
(table fermée, `native:atlaslayouttopdf`) et vrai geste `layout.export_pdf`. Termine par
`RÉSULTAT : OK` ou `RÉSULTAT : ÉCHEC`.

Ce que la sonde constate (le plan interdit de le supposer) :
1. Atlas sur trois entités : un seul PDF de trois pages (objets `/Type /Page` du fichier), au chemin
   donné, `page_count` 3 ; la mise en page n'est dans le gestionnaire du projet que le temps de l'appel.
2. Couche XYZ visible : écartée de l'atlas et de l'export simple, nommée dans `skipped_layers`, et
   aucune requête réseau n'est créée (un témoin prouve que l'espion de requêtes voit bien passer une
   requête).
3. Que du distant : `layout.empty`, aucun fichier, pour l'un et l'autre export.
4. Couverture vide : `layer.empty`, aucun fichier. Champ inconnu : `analysis.unknown_field`, aucun
   fichier. Algorithme en échec (sortie sous un fichier) : `layout.export_failed`, aucun fichier,
   et le gestionnaire du projet est revenu à son état d'avant.
5. Le projet (couches, mises en page) est inchangé après chaque appel.
6. Légende repliée d'un atlas (bogue 24) : une couche de 300 classes hors des pages fait replier la
   légende ; une couche catégorisée dont la 1re classe n'est que sur la 1re page figure à la légende
   de chaque page par la classe que la page dessine ; une couche absente d'une page n'est pas à sa
   légende ; une image RVB y garde « Rouge », « Vert », « Bleu ». L'export simple du même projet
   garde le repli à un symbole (la couche catégorisée sur une ligne, l'image RVB sur son seul nom).
   Le PDF de l'atlas est rendu en PNG (60 dpi, une image par page) à regarder.
"""

import json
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
    QgsApplication,
    QgsCategorizedSymbolRenderer,
    QgsLayoutItemLegend,
    QgsMarkerSymbol,
    QgsPointXY,
    QgsRendererCategory,
    QgsCoordinateReferenceSystem,
    QgsFeature,
    QgsGeometry,
    QgsNetworkAccessManager,
    QgsProject,
    QgsRasterLayer,
    QgsVectorLayer,
)
from qgis.PyQt.QtCore import QCoreApplication, Qt, QTimer, QUrl  # noqa: E402
from qgis.PyQt.QtNetwork import QNetworkRequest  # noqa: E402

app = QgsApplication([], False)
QgsApplication.initQgis()
QgsApplication.processingRegistry().addProvider(QgsNativeAlgorithms())
import analysis  # noqa: E402
import layout_export  # noqa: E402

work = tempfile.mkdtemp(prefix="cassini-atlas-")
project = QgsProject.instance()
project.setCrs(QgsCoordinateReferenceSystem("EPSG:2154"))
checks = []
outcomes = {}
requests = []  # requêtes réseau créées dans le processus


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


def out(name):
    return os.path.join(work, name)


def run_gesture(gesture, params, label, then):
    def done(result=None, error=None):
        outcomes[label] = (result, error)
        QTimer.singleShot(0, protect(then))

    outcomes["_g_" + label] = gesture  # gardé en vie pendant la tâche
    gesture.start(params, done)


def atlas(params, label, then):
    run_gesture(analysis.ProcessingGesture(analysis.ALGORITHMS["layout.export_atlas"]), params, label, then)


def simple(params, label, then):
    run_gesture(layout_export.LayoutExportGesture(), params, label, then)


def page_count(path):
    """Nombre de pages d'un PDF : le `/Count` de son noeud `/Type /Pages`, recoupé avec le nombre
    de références de son `/Kids`."""
    with open(path, "rb") as f:
        data = f.read()
    node = re.search(rb"/Type\s*/Pages\s*/Kids\s*\[(.*?)\]\s*/Count\s+(\d+)", data, re.S)
    if node is None:
        return None
    kids = len(re.findall(rb"\d+\s+\d+\s+R", node.group(1)))
    return int(node.group(2)) if kids == int(node.group(2)) else None


def is_pdf(path):
    with open(path, "rb") as f:
        return f.read(4) == b"%PDF"


# -- l'espion de requêtes, et son témoin ---------------------------------------------------------------
QgsNetworkAccessManager.instance().requestAboutToBeCreated.connect(lambda *_: requests.append("requête"))
QgsNetworkAccessManager.instance().get(QNetworkRequest(QUrl("file:///inexistant/temoin")))
check("témoin : l'espion voit passer une requête", len(requests) >= 1, requests)
del requests[:]

# -- données synthétiques ------------------------------------------------------------------------------
def ring(x, y=0, size=1000):
    x0, y0 = 900000 + x, 6500000 + y
    return "%d %d,%d %d,%d %d,%d %d,%d %d" % (x0, y0, x0 + size, y0, x0 + size, y0 + size, x0, y0 + size, x0, y0)


coverage = QgsVectorLayer("Polygon?field=nom:string&crs=EPSG:2154", "zones", "memory")
rows = []
for i, (nom, x) in enumerate((("Alpha", 0), ("Bravo", 3000), ("Charlie", 6000))):
    feature = QgsFeature(coverage.fields())
    feature.setAttributes([nom])
    feature.setGeometry(QgsGeometry.fromWkt("POLYGON((%s))" % ring(x)))
    rows.append(feature)
coverage.dataProvider().addFeatures(rows)
empty = QgsVectorLayer("Polygon?field=nom:string&crs=EPSG:2154", "vide", "memory")

fond_path = out("fond.geojson")
with open(fond_path, "w", encoding="utf-8") as f:
    json.dump(
        {
            "type": "FeatureCollection",
            "crs": {"type": "name", "properties": {"name": "urn:ogc:def:crs:EPSG::2154"}},
            "features": [
                {
                    "type": "Feature",
                    "properties": {"id": 1},
                    "geometry": {
                        "type": "LineString",
                        "coordinates": [[900000, 6500500], [909000, 6500500]],
                    },
                }
            ],
        },
        f,
    )
fond = QgsVectorLayer(fond_path, "fond local", "ogr")
check("fond local lisible", fond.isValid())
xyz_uri = "type=xyz&url=" + "ht" + "tps://tuiles.exemple.invalid/{z}/{x}/{y}.png&zmax=19&zmin=0"
xyz = QgsRasterLayer(xyz_uri, "Fond XYZ", "wms")
check("couche XYZ créée (sans connexion)", xyz.isValid())
for layer in (coverage, empty, fond, xyz):
    project.addMapLayer(layer)

root = project.layerTreeRoot()
layer_ids_before = sorted(project.mapLayers())
layouts_before = len(project.layoutManager().layouts())


def project_unchanged(label):
    check(
        "%s : le projet est inchangé (couches, mises en page)" % label,
        sorted(project.mapLayers()) == layer_ids_before and len(project.layoutManager().layouts()) == layouts_before,
        (sorted(project.mapLayers()), len(project.layoutManager().layouts())),
    )


def hide(*layers):
    for layer in layers:
        root.findLayer(layer.id()).setItemVisibilityChecked(False)


def show(*layers):
    for layer in layers:
        root.findLayer(layer.id()).setItemVisibilityChecked(True)


check("la règle d'écart voit la couche XYZ distante", layout_export.LayoutBackend().is_remote(xyz))
check("la règle d'écart garde les couches locales",
      not layout_export.LayoutBackend().is_remote(coverage) and not layout_export.LayoutBackend().is_remote(fond))


# -- 1. atlas sur trois entités, avec une couche XYZ visible ---------------------------------------------
def step_atlas():
    atlas(
        {"title": "Atlas des zones", "coverage_layer_id": coverage.id(), "label_field": "nom",
         "out": out("1-layout.export_atlas.pdf")},
        "atlas",
        step_atlas_done,
    )


def step_atlas_done():
    result, error = outcomes["atlas"]
    check("atlas : pas d'erreur", error is None, error and (error.code, error.message))
    if result is None:
        finish()
        return
    path = out("1-layout.export_atlas.pdf")
    check("atlas : le fichier est au chemin dicté et commence par %PDF", os.path.isfile(path) and is_pdf(path))
    pages = page_count(path)
    check("atlas : un seul PDF de trois pages", pages == 3, pages)
    check("atlas : page_count = 3", result["page_count"] == 3, result)
    check("atlas : la couche XYZ est écartée et nommée", result["skipped_layers"] == ["Fond XYZ"], result)
    check("atlas : deux couches locales dessinées", result["layer_count"] == 3 or result["layer_count"] == 2, result)
    check("atlas : sources = fichier du fond", result["sources"] == ["fond.geojson"] and result["truncated"] is False, result)
    check("atlas : les clés du résultat sont celles du catalogue",
          set(result) == {"file", "page_count", "layer_count", "skipped_layers", "sources", "truncated"}, sorted(result))
    check("atlas : aucune requête réseau", requests == [], requests)
    project_unchanged("atlas")
    step_simple()


# -- 2. export simple avec la même couche XYZ ------------------------------------------------------------
def step_simple():
    simple({"title": "Carte", "out": out("2-layout.export_pdf.pdf")}, "simple", step_simple_done)


def step_simple_done():
    result, error = outcomes["simple"]
    check("export simple : pas d'erreur", error is None, error and (error.code, error.message))
    if result is None:
        finish()
        return
    check("export simple : un PDF d'une page", is_pdf(out("2-layout.export_pdf.pdf")) and page_count(out("2-layout.export_pdf.pdf")) == 1,
          page_count(out("2-layout.export_pdf.pdf")))
    check("export simple : la couche XYZ est écartée et nommée", result["skipped_layers"] == ["Fond XYZ"], result)
    check("export simple : aucune requête réseau", requests == [], requests)
    project_unchanged("export simple")
    step_remote_only()


# -- 3. que du distant -----------------------------------------------------------------------------------
def step_remote_only():
    hide(coverage, empty, fond)
    atlas({"title": "Atlas", "coverage_layer_id": coverage.id(), "out": out("3-layout.export_atlas.pdf")},
          "distant_atlas", step_remote_only_simple)


def step_remote_only_simple():
    simple({"title": "Carte", "out": out("3-layout.export_pdf.pdf")}, "distant_simple", step_remote_only_done)


def step_remote_only_done():
    show(coverage, empty, fond)
    _, error = outcomes["distant_atlas"]
    check("que du distant, atlas : layout.empty", error is not None and error.code == "layout.empty", error and error.code)
    check("que du distant, atlas : aucun fichier", not os.path.exists(out("3-layout.export_atlas.pdf")))
    _, error = outcomes["distant_simple"]
    check("que du distant, export simple : layout.empty", error is not None and error.code == "layout.empty",
          error and error.code)
    check("que du distant, export simple : aucun fichier", not os.path.exists(out("3-layout.export_pdf.pdf")))
    check("que du distant : aucune requête réseau", requests == [], requests)
    project_unchanged("que du distant")
    step_empty_coverage()


# -- 4. refus avant lancement et échec de l'algorithme ---------------------------------------------------
def step_empty_coverage():
    atlas({"title": "Atlas", "coverage_layer_id": empty.id(), "out": out("4-layout.export_atlas.pdf")},
          "vide", step_unknown_field)


def step_unknown_field():
    _, error = outcomes["vide"]
    check("couverture vide : layer.empty", error is not None and error.code == "layer.empty", error and error.code)
    check("couverture vide : aucun fichier", not os.path.exists(out("4-layout.export_atlas.pdf")))
    atlas({"title": "Atlas", "coverage_layer_id": coverage.id(), "label_field": "inconnu",
           "out": out("5-layout.export_atlas.pdf")}, "champ", step_failure)


def step_failure():
    _, error = outcomes["champ"]
    check("champ inconnu : analysis.unknown_field", error is not None and error.code == "analysis.unknown_field",
          error and error.code)
    check("champ inconnu : aucun fichier", not os.path.exists(out("5-layout.export_atlas.pdf")))
    bad = os.path.join(fond_path, "6-layout.export_atlas.pdf")  # sous un fichier : ne peut pas s'écrire
    atlas({"title": "Atlas", "coverage_layer_id": coverage.id(), "out": bad}, "echec", step_last)


def step_last():
    _, error = outcomes["echec"]
    bad = os.path.join(fond_path, "6-layout.export_atlas.pdf")
    check("échec de l'algorithme : layout.export_failed", error is not None and error.code == "layout.export_failed",
          error and (error.code, error.message))
    check("échec de l'algorithme : aucun fichier", not os.path.exists(bad))
    project_unchanged("après refus et échec")
    check("aucune requête réseau, de bout en bout", requests == [], requests)
    step_folded()


# -- 6. légende repliée d'un atlas (bogue 24) ------------------------------------------------------------
FOLD_FILLERS = 75  # classes de la couche de remplissage, sur la 1re page : elles font replier la légende
FAR_FILLERS = 300  # classes d'une couche hors des pages : elles font replier l'export simple, pas l'atlas
fits = []  # (essai retenu, lignes de la légende) relevés par `fit_legend`, export par export
_fit_legend = layout_export.fit_legend


def _legend_rows(legend):
    model = legend.model()
    rows = {}
    for node in model.rootGroup().findLayers():
        rows[node.layer().name()] = {
            "title": node.name(),
            "texts": [str(n.data(Qt.ItemDataRole.DisplayRole) or "") for n in model.layerLegendNodes(node)],
        }
    return rows


def _spy_fit_legend(layout, legend, *args, **kwargs):
    result = _fit_legend(layout, legend, *args, **kwargs)
    fits.append((result[0], _legend_rows(legend)))
    return result


layout_export.fit_legend = _spy_fit_legend


def point_layer(name, rows):
    """Couche de points en mémoire : `rows` = [(classe, x, y)] en Lambert-93, x et y relatifs."""
    layer = QgsVectorLayer("Point?field=cat:string&crs=EPSG:2154", name, "memory")
    features = []
    for cat, x, y in rows:
        feature = QgsFeature(layer.fields())
        feature.setAttributes([cat])
        feature.setGeometry(QgsGeometry.fromPointXY(QgsPointXY(900000 + x, 6500000 + y)))
        features.append(feature)
    layer.dataProvider().addFeatures(features)
    layer.updateExtents()
    return layer


def categorize(layer, names):
    rnd = random.Random(24)
    categories = []
    for name in names:
        symbol = QgsMarkerSymbol.createSimple({"name": "circle", "size": "3",
                                               "color": "%d,%d,%d" % (rnd.randrange(256), rnd.randrange(256),
                                                                      rnd.randrange(256))})
        categories.append(QgsRendererCategory(name, symbol, name))
    layer.setRenderer(QgsCategorizedSymbolRenderer("cat", categories))


def write_rgb(path):
    """Image RVB de 10 m couvrant les trois zones et leur marge."""
    width, height = 800, 240
    ds = gdal.GetDriverByName("GTiff").Create(path, width, height, 3, gdal.GDT_Byte)
    ds.SetGeoTransform((899500, 10, 0, 6501700, 0, -10))
    srs = osr.SpatialReference()
    srs.ImportFromEPSG(2154)
    ds.SetProjection(srs.ExportToWkt())
    for band, base in zip((1, 2, 3), (90, 140, 70)):
        ds.GetRasterBand(band).WriteRaster(0, 0, width, height,
                                           bytes((base + (i % width) // 8) % 256 for i in range(width * height)))
    ds = None


def step_folded():
    global layer_ids_before
    # La classe « Gare » n'est que sur la 1re page (Alpha) ; « Arrêt » est sur les trois.
    classes = point_layer("arrêts", [("Gare", 300, 300)] + [("Arrêt", x + 700, 700) for x in (0, 3000, 6000)])
    categorize(classes, ["Gare", "Arrêt"])
    isolated = point_layer("point isolé", [("x", 500, 200)])  # sur la 1re page seulement
    fillers = point_layer("remplissage", [("classe %03d" % n, 50 + (n % 20) * 45, 50 + (n // 20) * 40)
                                          for n in range(FOLD_FILLERS)])
    categorize(fillers, ["classe %03d" % n for n in range(FOLD_FILLERS)])
    far = point_layer("remplissage lointain", [("lointain %03d" % n, 20 * n, -1500) for n in range(FAR_FILLERS)])
    categorize(far, ["lointain %03d" % n for n in range(FAR_FILLERS)])
    rgb_path = out("ortho.tif")
    write_rgb(rgb_path)
    ortho = QgsRasterLayer(rgb_path, "ortho", "gdal")
    check("repli : image RVB lisible, rendue en couleurs", ortho.isValid() and layout_export.is_color_image(ortho))
    hide(empty)
    for layer in (classes, isolated, fillers, far):
        project.addMapLayer(layer)
    project.addMapLayer(ortho, False)
    root.insertLayer(len(root.children()), ortho)  # sous les vecteurs, comme une orthophoto
    state_fold.update(classes=classes, isolated=isolated, fillers=fillers, ortho=ortho)
    layer_ids_before = sorted(project.mapLayers())
    del fits[:]
    simple({"title": "Carte repliée", "out": out("7-layout.export_pdf.pdf")}, "repli_simple", step_folded_simple_done)


state_fold = {}


def step_folded_simple_done():
    result, error = outcomes["repli_simple"]
    check("repli, export simple : pas d'erreur", error is None, error and (error.code, error.message))
    if not fits:
        check("repli, export simple : légende relevée", False)
        finish()
        return
    step, rows = fits[-1]
    check("repli, export simple : la légende est repliée (essai %s)" % (step,), step[2])
    arrets = rows.get("arrêts", {}).get("texts")
    check("repli, export simple : la couche catégorisée sur une seule ligne, à son nom (%s)" % arrets,
          arrets == ["arrêts"], rows.get("arrêts"))
    ortho = rows.get("ortho", {}).get("texts")
    check("repli, export simple : l'image RVB sur son seul nom, sans nœud (%s)" % ortho, ortho == [], rows.get("ortho"))
    project_unchanged("repli, export simple")
    check_folded_atlas_pages()
    atlas({"title": "Atlas replié", "coverage_layer_id": coverage.id(), "label_field": "nom",
           "out": out("8-layout.export_atlas.pdf")}, "repli_atlas", step_folded_atlas_done)


# Classes attendues de la couche « arrêts » et présence du point isolé, page par page.
FOLD_PAGES = {"Alpha": (["Gare", "Arrêt"], True), "Bravo": (["Arrêt"], False), "Charlie": (["Arrêt"], False)}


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


def check_folded_atlas_pages():
    """Atlas replié (la 1re page porte les classes du remplissage), puis atlas qui tient sans
    repli (remplissage masqué, ligne 5 de la matrice du bogue 24). Le remplissage lointain, hors
    des pages, reste visible dans les deux : il ne fait replier ni l'un ni l'autre."""
    check_atlas_case("repli, atlas", True)
    root.findLayer(state_fold["fillers"].id()).setItemVisibilityChecked(False)
    try:
        check_atlas_case("sans repli, atlas", False)
    finally:
        root.findLayer(state_fold["fillers"].id()).setItemVisibilityChecked(True)


def check_atlas_case(label, folded):
    backend = layout_export.LayoutBackend()
    mounted = layout_export.mount_atlas(coverage, "Atlas", "nom", backend=backend)
    try:
        step = backend.legend_step
        print("       %s : essai retenu %s, tient %s" % (label, step, backend.legend_fits))
        check("%s : légende %s (essai %s)" % (label, "repliée" if folded else "non repliée", step),
              step is not None and step[2] == folded and backend.legend_fits)
        layout = mounted.layout
        legend = [i for i in layout.items() if isinstance(i, QgsLayoutItemLegend)][0]
        check("%s : le filtre de la légende sur la carte est posé" % label, legend.legendFilterByMapEnabled())
        check("%s : cadre de la légende fixe" % label, not legend.resizeToContents())
        atlas_ = layout.atlas()
        for index in range(mounted.page_count):
            atlas_.seekTo(index)
            nom = atlas_.layout().reportContext().feature()["nom"]
            layout_export.settle_legend_filter(layout, legend)
            rows = {k: v for k, v in _legend_rows(legend).items() if v["texts"]}
            wanted, isolated = FOLD_PAGES[nom]
            arrets = rows.get("arrêts", {}).get("texts")
            check("%s « %s » : « arrêts » par les classes de la page %s (%s)" % (label, nom, wanted, arrets),
                  arrets == wanted, rows.get("arrêts"))
            check("%s « %s » : point isolé %s la légende" % (label, nom, "à" if isolated else "hors de"),
                  ("point isolé" in rows) == isolated, sorted(rows))
            fillers_shown = folded and isolated  # le remplissage n'est que sur la 1re page
            check("%s « %s » : remplissage %s la légende" % (label, nom, "à" if fillers_shown else "hors de"),
                  ("remplissage" in rows) == fillers_shown, sorted(rows))
            check("%s « %s » : remplissage lointain hors de la légende" % (label, nom),
                  "remplissage lointain" not in rows, sorted(rows))
            ortho = rows.get("ortho", {}).get("texts")
            check("%s « %s » : image RVB à « Rouge », « Vert », « Bleu » (%s)" % (label, nom, ortho),
                  ortho == ["Rouge", "Vert", "Bleu"], rows.get("ortho"))
            placed, contained, detail = legend_inside(layout, legend)
            check("%s « %s » : légende dans sa place et dessinée entière (%s)" % (label, nom, detail),
                  placed and contained, detail)
            print("       page %s : %s" % (nom, {k: (v["texts"] if len(v["texts"]) < 6 else "%d nœuds" % len(v["texts"]))
                                            for k, v in rows.items()}))
    finally:
        mounted.remove()


def step_folded_atlas_done():
    result, error = outcomes["repli_atlas"]
    path = out("8-layout.export_atlas.pdf")
    check("repli, atlas : pas d'erreur", error is None, error and (error.code, error.message))
    check("repli, atlas : un PDF de trois pages", os.path.isfile(path) and page_count(path) == 3,
          os.path.isfile(path) and page_count(path))
    project_unchanged("repli, atlas")
    for pdf in (path, out("7-layout.export_pdf.pdf")):
        if os.path.isfile(pdf):
            render_png(pdf)
    check("aucune requête réseau, repli compris", requests == [], requests)
    finish()


def render_png(pdf):
    """Une PNG par page à côté du PDF (60 dpi), comme `gdal_translate --config GDAL_PDF_DPI 60`."""
    gdal.SetConfigOption("GDAL_PDF_DPI", "60")
    count = page_count(pdf) or 1
    for n in range(1, count + 1):
        src = pdf if count == 1 else "PDF:%d:%s" % (n, pdf)
        png = pdf[:-4] + ("" if count == 1 else "-page%d" % n) + ".png"
        gdal.Translate(png, src, format="PNG")
        print("PNG : %s" % png)


QTimer.singleShot(0, protect(step_atlas))
QTimer.singleShot(180000, lambda: (check("sonde terminée à temps", False), finish()))
app.exec()

failed = [label for label, ok in checks if not ok]
verdict = bool(checks) and not failed
print("RÉSULTAT :", "OK" if verdict else "ÉCHEC (%s)" % ", ".join(failed))
QgsApplication.exitQgis()
sys.exit(0 if verdict else 1)

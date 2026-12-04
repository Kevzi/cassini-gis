"""Tests sans QGIS du geste layout.export_pdf : fond en doublure."""

import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "cassini_qgis"))

import layout_export  # noqa: E402


class FakeLayer:
    def __init__(self, lid, source, box):
        self.lid, self.source, self.box = lid, source, box


class FakeBackend:
    def __init__(
        self, layers=(), fail=False, partial=False, center=None, held=None, frame=None, crs="EPSG:2154", grid_frame=None
    ):
        self.layers = list(layers)
        self.fail, self.partial = fail, partial
        self.center = center  # centre de la carte de QGIS ; None : pas de carte
        self.held = held  # échelle relue sur la carte ; None : celle demandée
        self.frame = frame  # emprise de la carte de mise en page ; None : voir `export_pdf`
        self.crs = crs
        self.grid_frame = grid_frame  # cadre de la carte dans le système de la grille
        self.known = {2154, 4326, 32631, 32632}
        self.exported = None
        self.scale = "jamais passée"
        self.center_asked = []
        self.reprojected = []

    def canvas_center(self, authid):
        self.center_asked.append(authid)
        return self.center

    def reproject_point(self, x, y, from_authid, to_authid):
        """Doublure : décale de (+10, +5) d'un système à l'autre ; None hors domaine."""
        self.reprojected.append((x, y, from_authid, to_authid))
        if from_authid == to_authid:
            return (x, y)
        if from_authid == "EPSG:9999":
            return None
        return (x + 10.0, y + 5.0)

    def knows(self, epsg):
        return epsg in self.known

    def project_crs(self):
        return self.crs

    def visible_layers(self):
        return list(self.layers)

    skipped = ()  # noms des couches distantes cochées, que le vrai fond écarte

    def skipped_layers(self):
        return list(self.skipped)

    def id_of(self, layer):
        return layer.lid

    def source_of(self, layer):
        return layer.source

    def extent_of(self, layer, to_authid=None):
        return layer.box

    def is_vector(self, layer):
        return not layer.source.lower().endswith((".tif", ".tiff", ".asc", ".vrt"))

    # Détail des sources (epic 10, entrée 31) : rien par défaut, comme QGIS qui ne sait pas.
    project_folder, project_stem = "", ""
    resolutions, metadata_dates, file_dates = {}, {}, {}

    def project_dir(self):
        return self.project_folder

    def project_name(self):
        return self.project_stem

    def resolution_of(self, layer):
        return self.resolutions.get(layer.lid)

    def metadata_date(self, layer):
        return self.metadata_dates.get(layer.lid)

    def file_date(self, path):
        return self.file_dates.get(path)

    def export_pdf(self, layers, title, sources_text, out, authid, box, **kwargs):
        self.exported = (layers, title, sources_text, out, authid, box)
        self.kwargs = kwargs
        scale = kwargs.get("scale")
        grid = kwargs.get("grid")
        if grid is not None:
            # Comme le vrai fond : la densité est jugée avant l'export, aucun fichier n'est écrit.
            # Par défaut, un cadre de 10 km de côté (0,2° × 0,1° pour un graticule).
            default = (0.0, 0.0, 10000.0, 10000.0) if grid["projected"] else (2.3, 48.7, 2.5, 48.8)
            layout_export.check_grid_density(self.grid_frame or default, grid["interval"])
        if self.partial:
            with open(out, "wb") as f:
                f.write(b"%PD")  # fichier à demi écrit
        if self.fail:
            raise RuntimeError("disque plein")
        with open(out, "wb") as f:
            f.write(b"%PDF-1.7")
        held = self.held if self.held is not None else (scale if scale is not None else 31234.5)
        frame = self.frame
        if frame is None:
            # Cadre à l'échelle : 2 km de côté autour du centre reçu ; sinon le rectangle reçu.
            cx, cy = (box[0] + box[2]) / 2, (box[1] + box[3]) / 2
            frame = (cx - 1000.0, cy - 1000.0, cx + 1000.0, cy + 1000.0) if scale is not None else box
        done = {"items": list(layout_export.EXPECTED_ITEMS), "scale": held, "extent": frame}
        if getattr(self, "warnings", None):
            done["warnings"] = list(self.warnings)
        return done


def run(backend, params):
    queue, calls = [], []
    g = layout_export.LayoutExportGesture(backend, queue.append)
    g.start(params, lambda result=None, error=None: calls.append((result, error)))
    assert calls == []  # asynchrone : rien avant l'ordonnanceur
    while queue:
        queue.pop(0)()
    assert len(calls) == 1
    return calls[0], g


TWO = [
    FakeLayer("a", r"C:\Users\x\proj\gares.gpkg|layername=gares", (0.0, 0.0, 10.0, 20.0)),
    FakeLayer("b", "/home/x/communes.shp", (5.0, -10.0, 30.0, 8.0)),
]


class LayoutExportTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "1-layout.export_pdf.pdf")

    def tearDown(self):
        self.dir.cleanup()

    def test_export_writes_the_file_and_reports(self):
        backend = FakeBackend(TWO)
        (result, error), gesture = run(backend, {"title": "  Ma carte ", "out": self.out})
        self.assertIsNone(error)
        self.assertEqual(
            result,
            {"file": self.out, "page_count": 1, "layer_count": 2, "skipped_layers": [],
             "sources": ["gares.gpkg", "communes.shp"], "truncated": False,
             "source_details": [
                 {"source": "gares.gpkg", "resolution": None, "date": None, "date_origin": None},
                 {"source": "communes.shp", "resolution": None, "date": None, "date_origin": None},
             ]},
        )
        with open(self.out, "rb") as f:
            self.assertTrue(f.read().startswith(b"%PDF"))
        layers, title, sources_text, out, authid, box = backend.exported
        self.assertEqual((title, out, authid), ("Ma carte", self.out, "EPSG:2154"))
        self.assertEqual(sources_text, "Sources : gares.gpkg, communes.shp")
        self.assertNotIn("Users", sources_text)  # jamais de chemin absolu
        self.assertLess(box[0], -0.0)  # marge autour de l'emprise réunie (0, -10, 30, 20)
        self.assertGreater(box[2], 30.0)
        self.assertEqual(gesture.items_placed, list(layout_export.EXPECTED_ITEMS))

    def test_no_visible_layer_is_refused_without_file(self):
        (result, error), _ = run(FakeBackend([]), {"title": "Carte", "out": self.out})
        self.assertIsNone(result)
        self.assertEqual(error.code, "layout.empty")
        self.assertFalse(os.path.exists(self.out))

    def test_blank_title_is_refused(self):
        for title in ("", "   ", None, 3):
            (result, error), _ = run(FakeBackend(TWO), {"title": title, "out": self.out})
            self.assertEqual(error.code, "layout.bad_params")
        self.assertFalse(os.path.exists(self.out))

    def test_missing_out_is_refused(self):
        (_, error), _ = run(FakeBackend(TWO), {"title": "Carte"})
        self.assertEqual(error.code, "layout.bad_params")

    def test_non_file_layers_are_drawn_but_not_listed(self):
        layers = [
            FakeLayer("m", "Point?crs=EPSG:2154&field=id:integer", (0.0, 0.0, 1.0, 1.0)),
            FakeLayer("p", "dbname='x' host=h user='u' password='secret' table=t", (0.0, 0.0, 1.0, 1.0)),
            FakeLayer("f", "/d/gares.gpkg|layername=g", (0.0, 0.0, 1.0, 1.0)),
        ]
        (result, error), _ = run(FakeBackend(layers), {"title": "Carte", "out": self.out})
        self.assertIsNone(error)
        self.assertEqual(result["layer_count"], 3)
        self.assertEqual(result["sources"], ["gares.gpkg"])

    def test_only_non_file_layers_still_exports(self):
        layers = [FakeLayer("m", "Point?crs=EPSG:2154", (3.0, 3.0, 3.0, 3.0))]
        backend = FakeBackend(layers)
        (result, error), _ = run(backend, {"title": "Carte", "out": self.out})
        self.assertIsNone(error)
        self.assertEqual(result["sources"], [])
        box = backend.exported[5]
        self.assertLess(box[0], box[2])  # un point seul reçoit une marge

    def test_the_map_is_framed_on_vector_layers_the_dem_staying_behind(self):
        # Un MNT de 0 à 100 autour de vecteurs de 40 à 60 : le cadre suit les vecteurs, marge de 5 %.
        layers = [
            FakeLayer("g", "/d/gares.gpkg|layername=g", (40.0, 40.0, 60.0, 50.0)),
            FakeLayer("z", "/d/zones.shp", (45.0, 42.0, 55.0, 60.0)),
            FakeLayer("mnt", "/d/mnt.tif", (0.0, 0.0, 100.0, 100.0)),
        ]
        backend = FakeBackend(layers)
        (result, error), _ = run(backend, {"title": "Carte", "out": self.out})
        self.assertIsNone(error)
        self.assertEqual(backend.exported[5], (39.0, 39.0, 61.0, 61.0))
        self.assertEqual(result["layer_count"], 3)  # le MNT reste sur la carte, en fond

    def test_without_vector_layers_the_map_is_framed_on_the_rasters(self):
        layers = [FakeLayer("mnt", "/d/mnt.tif", (0.0, 0.0, 100.0, 100.0))]
        backend = FakeBackend(layers)
        (_, error), _ = run(backend, {"title": "Carte", "out": self.out})
        self.assertIsNone(error)
        self.assertEqual(backend.exported[5], (-5.0, -5.0, 105.0, 105.0))

    def test_sources_are_bounded_and_deduplicated(self):
        layers = [FakeLayer(str(i), "/d/f%d.shp" % i, (0.0, 0.0, 1.0, 1.0)) for i in range(60)]
        layers.append(FakeLayer("dup", "/autre/f0.shp", (0.0, 0.0, 1.0, 1.0)))
        (result, _), _ = run(FakeBackend(layers), {"title": "Carte", "out": self.out})
        self.assertEqual(len(result["sources"]), layout_export.MAX_SOURCES)
        self.assertTrue(result["truncated"])
        self.assertEqual(result["layer_count"], 61)

    def test_failed_export_leaves_no_partial_file(self):
        (result, error), _ = run(FakeBackend(TWO, fail=True, partial=True), {"title": "Carte", "out": self.out})
        self.assertIsNone(result)
        self.assertEqual(error.code, "layout.export_failed")
        self.assertFalse(os.path.exists(self.out))

    def test_layers_without_extent_are_empty(self):
        layers = [FakeLayer("v", "/d/vide.gpkg", None)]
        (_, error), _ = run(FakeBackend(layers), {"title": "Carte", "out": self.out})
        self.assertEqual(error.code, "layout.empty")

    def test_leave_out_removes_the_layer_its_source_and_its_count(self):
        backend = FakeBackend(TWO)
        params = {"title": "Carte", "out": self.out, "leave_out": ["a", "inconnue"]}
        (result, error), _ = run(backend, params)
        self.assertIsNone(error)
        self.assertEqual(result["layer_count"], 1)
        self.assertEqual(result["sources"], ["communes.shp"])
        layers, _, sources_text, _, _, box = backend.exported
        self.assertEqual([layer.lid for layer in layers], ["b"])
        self.assertEqual(sources_text, "Sources : communes.shp")
        # Emprise de « b » seule (5, -10, 30, 8), marge de 5 % du plus grand côté (25 → 1,25).
        self.assertEqual(box, (3.75, -11.25, 31.25, 9.25))
        # La couche laissée hors de la carte reste dans le projet.
        self.assertEqual([layer.lid for layer in backend.layers], ["a", "b"])

    def test_empty_or_absent_leave_out_changes_nothing(self):
        for extra in ({}, {"leave_out": []}):
            backend = FakeBackend(TWO)
            (result, error), _ = run(backend, dict({"title": "Carte", "out": self.out}, **extra))
            self.assertIsNone(error)
            self.assertEqual(result["layer_count"], 2)
            self.assertEqual(result["sources"], ["gares.gpkg", "communes.shp"])

    def test_all_layers_left_out_is_empty(self):
        params = {"title": "Carte", "out": self.out, "leave_out": ["a", "b"]}
        (_, error), _ = run(FakeBackend(TWO), params)
        self.assertEqual(error.code, "layout.empty")
        self.assertFalse(os.path.exists(self.out))

    def test_bad_leave_out_is_refused(self):
        for bad in ("a", [3], None):
            params = {"title": "Carte", "out": self.out, "leave_out": bad}
            (_, error), _ = run(FakeBackend(TWO), params)
            self.assertEqual(error.code, "layout.bad_params")

    def test_scale_is_held_centered_on_the_qgis_map(self):
        backend = FakeBackend(TWO, center=(100.0, 200.0))
        (result, error), gesture = run(backend, {"title": "Carte", "out": self.out, "scale": 25000})
        self.assertIsNone(error)
        self.assertEqual(result["scale"], 25000)
        self.assertEqual(result["center"], {"x": 100.0, "y": 200.0, "epsg": 2154})
        self.assertEqual(backend.kwargs, {"scale": 25000})
        self.assertEqual(backend.center_asked, ["EPSG:2154"])
        box = backend.exported[5]
        self.assertEqual(((box[0] + box[2]) / 2, (box[1] + box[3]) / 2), (100.0, 200.0))
        self.assertLess(box[0], box[2])
        self.assertTrue(os.path.isfile(self.out))
        self.assertEqual(gesture.items_placed, list(layout_export.EXPECTED_ITEMS))

    def test_without_qgis_map_the_center_is_the_layers_one(self):
        backend = FakeBackend(TWO)  # sans interface : pas de carte
        (result, error), _ = run(backend, {"title": "Carte", "out": self.out, "scale": 25000})
        self.assertIsNone(error)
        self.assertEqual(result["scale"], 25000)
        box = backend.exported[5]
        # Emprise réunie (0, -10, 30, 20) : centre (15, 5).
        self.assertEqual(((box[0] + box[2]) / 2, (box[1] + box[3]) / 2), (15.0, 5.0))
        self.assertEqual(result["center"], {"x": 15.0, "y": 5.0, "epsg": 2154})

    def test_without_scale_the_backend_gets_the_same_arguments_as_before(self):
        for extra in ({}, {"scale": None}):
            backend = FakeBackend(TWO, center=(100.0, 200.0))
            (result, error), _ = run(backend, dict({"title": "Carte", "out": self.out}, **extra))
            self.assertIsNone(error)
            self.assertNotIn("scale", result)
            self.assertNotIn("center", result)
            self.assertEqual(backend.kwargs, {})
            self.assertEqual(backend.center_asked, [])
            # Cadrage d'avant : emprise réunie (0, -10, 30, 20) avec sa marge de 5 % (1,5).
            self.assertEqual(backend.exported[5], (-1.5, -11.5, 31.5, 21.5))

    def test_bad_scale_is_refused_before_qgis(self):
        for bad in (0, -5, 99, 100000001, 2.5, "25000", True, [25000]):
            backend = FakeBackend(TWO)
            (result, error), _ = run(backend, {"title": "Carte", "out": self.out, "scale": bad})
            self.assertIsNone(result)
            self.assertEqual(error.code, "layout.bad_params", bad)
            self.assertIsNone(backend.exported)
        self.assertFalse(os.path.exists(self.out))

    def test_bounds_are_accepted(self):
        for scale in (100, 100000000):
            (result, error), _ = run(FakeBackend(TWO), {"title": "Carte", "out": self.out, "scale": scale})
            self.assertIsNone(error)
            self.assertEqual(result["scale"], scale)

    def test_scale_not_held_leaves_no_file(self):
        for held in (25001.0, 24000):
            backend = FakeBackend(TWO, held=held)
            (result, error), _ = run(backend, {"title": "Carte", "out": self.out, "scale": 25000})
            self.assertIsNone(result)
            self.assertEqual(error.code, "layout.export_failed")
            self.assertFalse(os.path.exists(self.out))

    def test_scale_read_back_is_rounded(self):
        backend = FakeBackend(TWO, held=24999.9999)
        (result, error), _ = run(backend, {"title": "Carte", "out": self.out, "scale": 25000})
        self.assertIsNone(error)
        self.assertEqual(result["scale"], 25000)

    def test_a_given_center_wins_over_the_qgis_map(self):
        # Au rejeu, le noyau repasse le centre journalisé : la vue de QGIS a bougé, peu importe.
        backend = FakeBackend(TWO, center=(100.0, 200.0))
        logged = {"x": 15.0, "y": 5.0, "epsg": 2154}
        params = {"title": "Carte", "out": self.out, "scale": 25000, "center": logged}
        (result, error), _ = run(backend, params)
        self.assertIsNone(error)
        self.assertEqual(backend.center_asked, [])
        box = backend.exported[5]
        self.assertEqual(((box[0] + box[2]) / 2, (box[1] + box[3]) / 2), (15.0, 5.0))
        # Rendu inchangé : le rejeu compare un résultat identique.
        self.assertEqual(result["center"], logged)
        self.assertEqual(result["scale"], 25000)

    def test_the_center_is_rounded_to_six_decimals(self):
        # Un flottant à 17 chiffres pourrait être relu par le noyau à un ULP près : le centre
        # est arrondi avant de cadrer et d'être rendu.
        near = [FakeLayer("c", "/d/c.gpkg", (650000.0, 6850000.0, 655000.0, 6855000.0))]
        backend = FakeBackend(near, center=(652341.1234567891, 6851234.9876543219))
        (result, error), _ = run(backend, {"title": "Carte", "out": self.out, "scale": 25000})
        self.assertIsNone(error)
        self.assertEqual(result["center"], {"x": 652341.123457, "y": 6851234.987654, "epsg": 2154})
        box = backend.exported[5]
        self.assertAlmostEqual((box[0] + box[2]) / 2, 652341.123457, places=6)
        # Au rejeu, le centre arrondi reçu est rendu tel quel.
        backend = FakeBackend(near, center=(100.0, 200.0))
        params = {"title": "Carte", "out": self.out, "scale": 25000, "center": result["center"]}
        (again, error), _ = run(backend, params)
        self.assertIsNone(error)
        self.assertEqual(again["center"], result["center"])

    def test_a_center_in_another_system_is_reprojected(self):
        backend = FakeBackend(TWO)
        params = {"title": "Carte", "out": self.out, "scale": 25000, "center": {"x": 2.4, "y": 48.7, "epsg": 4326}}
        (result, error), _ = run(backend, params)
        self.assertIsNone(error)
        self.assertEqual(backend.reprojected, [(2.4, 48.7, "EPSG:4326", "EPSG:2154")])
        self.assertEqual(result["center"], {"x": 12.4, "y": 53.7, "epsg": 2154})

    def test_a_center_that_cannot_be_reprojected_is_refused(self):
        params = {"title": "Carte", "out": self.out, "scale": 25000, "center": {"x": 1.0, "y": 2.0, "epsg": 9999}}
        backend = FakeBackend(TWO)
        (result, error), _ = run(backend, params)
        self.assertIsNone(result)
        self.assertEqual(error.code, "layout.bad_params")
        self.assertIsNone(backend.exported)

    def test_a_bad_center_is_refused_before_qgis(self):
        for bad in (
            {"x": 1.0, "y": 2.0},
            {"x": 1.0, "y": 2.0, "epsg": 2154, "z": 0.0},
            {"x": "1", "y": 2.0, "epsg": 2154},
            {"x": True, "y": 2.0, "epsg": 2154},
            {"x": float("nan"), "y": 2.0, "epsg": 2154},
            {"x": 1.0, "y": 2.0, "epsg": 0},
            {"x": 1.0, "y": 2.0, "epsg": "2154"},
            [1.0, 2.0],
            "ici",
        ):
            backend = FakeBackend(TWO)
            params = {"title": "Carte", "out": self.out, "scale": 25000, "center": bad}
            (result, error), _ = run(backend, params)
            self.assertEqual(error.code, "layout.bad_params", bad)
            self.assertIsNone(backend.exported)

    def test_without_scale_a_center_changes_nothing(self):
        backend = FakeBackend(TWO)
        params = {"title": "Carte", "out": self.out, "center": {"x": 1.0, "y": 2.0, "epsg": 2154}}
        (result, error), _ = run(backend, params)
        self.assertIsNone(error)
        self.assertNotIn("center", result)
        self.assertEqual(backend.exported[5], (-1.5, -11.5, 31.5, 21.5))

    def test_a_project_without_epsg_code_refuses_a_scale(self):
        for crs in ("", "USER:100000", "IGNF:LAMB93"):
            backend = FakeBackend(TWO, crs=crs)
            (result, error), _ = run(backend, {"title": "Carte", "out": self.out, "scale": 25000})
            self.assertEqual(error.code, "layout.bad_params", crs)
            self.assertIsNone(backend.exported)
        # Sans échelle, l'export d'avant reste permis.
        (result, error), _ = run(FakeBackend(TWO, crs="USER:100000"), {"title": "Carte", "out": self.out})
        self.assertIsNone(error)

    def test_an_empty_frame_is_refused_without_file(self):
        # La vue de QGIS montre une zone sans donnée : aucune couche ne touche le cadre.
        backend = FakeBackend(TWO, center=(5000.0, 5000.0), frame=(4000.0, 4000.0, 6000.0, 6000.0))
        (result, error), gesture = run(backend, {"title": "Carte", "out": self.out, "scale": 25000})
        self.assertIsNone(result)
        self.assertEqual(error.code, "layout.empty")
        self.assertIn("déplacez la vue", error.message)
        self.assertFalse(os.path.exists(self.out))
        self.assertEqual(gesture.items_placed, [])

    def test_a_frame_touching_one_layer_exports(self):
        # Le cadre touche le bord de « b » (5, -10, 30, 8) : la carte n'est pas vide.
        backend = FakeBackend(TWO, center=(35.0, 0.0), frame=(30.0, -5.0, 40.0, 5.0))
        (result, error), _ = run(backend, {"title": "Carte", "out": self.out, "scale": 25000})
        self.assertIsNone(error)
        self.assertTrue(os.path.isfile(self.out))

    def test_without_scale_the_frame_is_not_checked(self):
        backend = FakeBackend(TWO, frame=(4000.0, 4000.0, 6000.0, 6000.0))
        (result, error), _ = run(backend, {"title": "Carte", "out": self.out})
        self.assertIsNone(error)

    def test_scale_not_held_does_not_announce_items(self):
        backend = FakeBackend(TWO, held=24000)
        (_, error), gesture = run(backend, {"title": "Carte", "out": self.out, "scale": 25000})
        self.assertEqual(error.code, "layout.export_failed")
        self.assertEqual(gesture.items_placed, [])

    def test_defaults_keep_the_backend_arguments_unchanged(self):
        backend = FakeBackend(TWO)
        (result, error), _ = run(backend, {"title": "Carte", "out": self.out})
        self.assertIsNone(error)
        self.assertEqual(backend.kwargs, {})
        self.assertEqual(layout_export.page_dimensions(None), (297.0, 210.0))
        self.assertEqual(set(result), {"file", "page_count", "layer_count", "skipped_layers", "sources", "truncated", "source_details"})
        for extra in ({"page_size": None}, {"orientation": None}, {"grid": None}):
            backend = FakeBackend(TWO)
            (_, error), _ = run(backend, dict({"title": "Carte", "out": self.out}, **extra))
            self.assertIsNone(error)
            self.assertEqual(backend.kwargs, {}, extra)

    def test_a3_landscape_with_a_utm_km_grid(self):
        backend = FakeBackend(TWO)
        grid = {"kind": "projected", "epsg": 32631, "interval": {"value": 1, "unit": "km"}}
        (result, error), _ = run(backend, {"title": "Carte", "out": self.out, "page_size": "a3", "grid": grid})
        self.assertIsNone(error)
        self.assertEqual(
            backend.kwargs,
            {"page": ("a3", "landscape"), "grid": {"authid": "EPSG:32631", "interval": 1000.0, "projected": True}},
        )
        self.assertEqual(layout_export.page_dimensions(backend.kwargs["page"]), (420.0, 297.0))
        self.assertNotIn("grid", result)  # le résultat ne change pas
        self.assertTrue(os.path.isfile(self.out))

    def test_portrait_with_a_degree_graticule(self):
        backend = FakeBackend(TWO)
        grid = {"kind": "degrees", "interval": {"value": 0.01, "unit": "deg"}}
        params = {"title": "Carte", "out": self.out, "page_size": "a4", "orientation": "portrait", "grid": grid}
        (result, error), _ = run(backend, params)
        self.assertIsNone(error)
        self.assertEqual(backend.kwargs["page"], ("a4", "portrait"))
        self.assertEqual(layout_export.page_dimensions(backend.kwargs["page"]), (210.0, 297.0))
        self.assertEqual(backend.kwargs["grid"], {"authid": "EPSG:4326", "interval": 0.01, "projected": False})

    def test_orientation_alone_is_an_a4(self):
        backend = FakeBackend(TWO)
        (_, error), _ = run(backend, {"title": "Carte", "out": self.out, "orientation": "portrait"})
        self.assertIsNone(error)
        self.assertEqual(backend.kwargs, {"page": ("a4", "portrait")})
        self.assertEqual(layout_export.page_dimensions(("a0", "landscape")), (1189.0, 841.0))

    def test_grads_become_degrees(self):
        backend = FakeBackend(TWO)
        for interval, degrees in (({"value": 1, "unit": "gon"}, 0.9), ({"value": 0.5}, 0.5)):
            grid = {"kind": "degrees", "interval": interval}
            (_, error), _ = run(backend, {"title": "Carte", "out": self.out, "grid": grid})
            self.assertIsNone(error)
            self.assertAlmostEqual(backend.kwargs["grid"]["interval"], degrees)
            self.assertEqual(backend.kwargs["grid"]["authid"], "EPSG:4326")

    def test_values_outside_the_lists_are_refused_without_file(self):
        km = {"value": 1, "unit": "km"}
        for extra in (
            {"page_size": "a5"},
            {"page_size": "A4"},
            {"page_size": 4},
            {"orientation": "paysage"},
            {"orientation": True},
            {"grid": {"kind": "mgrs", "interval": km}},
            {"grid": {"interval": km}},
            {"grid": "utm"},
            {"grid": {"kind": "projected", "interval": km}},
            {"grid": {"kind": "projected", "epsg": "32631", "interval": km}},
            {"grid": {"kind": "projected", "epsg": True, "interval": km}},
            {"grid": {"kind": "projected", "epsg": 32631, "interval": {"value": 1, "unit": "deg"}}},
            {"grid": {"kind": "projected", "epsg": 32631, "interval": {"value": 1}}},
            {"grid": {"kind": "degrees", "interval": km}},
            {"grid": {"kind": "degrees", "epsg": 4326, "interval": {"value": 1}}},
            {"grid": {"kind": "degrees"}},
        ):
            backend = FakeBackend(TWO)
            (result, error), _ = run(backend, dict({"title": "Carte", "out": self.out}, **extra))
            self.assertIsNone(result, extra)
            self.assertEqual(error.code, "layout.bad_params", extra)
            self.assertIsNone(backend.exported, extra)
        self.assertFalse(os.path.exists(self.out))

    def test_a_null_or_negative_interval_is_refused(self):
        for interval in (
            {"value": 0, "unit": "km"},
            {"value": -1, "unit": "m"},
            {"value": float("nan"), "unit": "m"},
            {"value": "1", "unit": "m"},
        ):
            for grid in (
                {"kind": "projected", "epsg": 32631, "interval": interval},
                {"kind": "degrees", "interval": dict(interval, unit="deg")},
            ):
                backend = FakeBackend(TWO)
                (_, error), _ = run(backend, {"title": "Carte", "out": self.out, "grid": grid})
                self.assertEqual(error.code, "layout.bad_params", grid)
                self.assertIsNone(backend.exported)
        self.assertFalse(os.path.exists(self.out))

    def test_an_unknown_grid_system_is_refused_without_file(self):
        backend = FakeBackend(TWO)
        grid = {"kind": "projected", "epsg": 999999, "interval": {"value": 1, "unit": "km"}}
        (result, error), _ = run(backend, {"title": "Carte", "out": self.out, "grid": grid})
        self.assertIsNone(result)
        self.assertEqual(error.code, "data.unknown_crs")
        self.assertIn("999999", error.message)
        self.assertIsNone(backend.exported)
        self.assertFalse(os.path.exists(self.out))

    def test_a_grid_epsg_zero_is_an_unknown_system(self):
        backend = FakeBackend(TWO)
        grid = {"kind": "projected", "epsg": 0, "interval": {"value": 1, "unit": "km"}}
        (result, error), _ = run(backend, {"title": "Carte", "out": self.out, "grid": grid})
        self.assertIsNone(result)
        self.assertEqual(error.code, "data.unknown_crs")
        self.assertIsNone(backend.exported)
        self.assertFalse(os.path.exists(self.out))

    def test_a_too_dense_grid_is_refused_without_file(self):
        # Cadre de 25 km de large, écart de 124 m : 202 lignes, au-delà de 200 : refusé avant l'export.
        backend = FakeBackend(TWO, grid_frame=(0.0, 0.0, 25000.0, 10000.0))
        grid = {"kind": "projected", "epsg": 32631, "interval": {"value": 124, "unit": "m"}}
        (result, error), gesture = run(backend, {"title": "Carte", "out": self.out, "grid": grid})
        self.assertIsNone(result)
        self.assertEqual(error.code, "layout.bad_params")
        self.assertIn("200", error.message)
        self.assertFalse(os.path.exists(self.out))
        self.assertEqual(gesture.items_placed, [])
        # 125 m : 201 lignes (bords compris), refusé ; 126 m : 199 lignes, permis.
        grid["interval"]["value"] = 125
        (_, error), _ = run(backend, {"title": "Carte", "out": self.out, "grid": grid})
        self.assertEqual(error.code, "layout.bad_params")
        grid["interval"]["value"] = 126
        (_, error), _ = run(backend, {"title": "Carte", "out": self.out, "grid": grid})
        self.assertIsNone(error)

    def test_grid_density_helper(self):
        layout_export.check_grid_density((0.0, 0.0, 199.0, 199.0), 1.0)  # 200 lignes : permis
        for frame, interval in (
            ((0.0, 0.0, 200.0, 1.0), 1.0),  # 201 lignes
            ((0.0, 0.0, 2.01, 1.0), 0.01),
            (None, 1.0),
            ((0.0, 0.0, float("inf"), 1.0), 1.0),
        ):
            with self.assertRaises(layout_export.GridError):
                layout_export.check_grid_density(frame, interval)
        self.assertEqual(
            [layout_export._decimals(v) for v in (1000.0, 0.01, 0.9, 0.25, 1e-9)],
            [0, 2, 1, 2, 6],
        )

    def test_fine_grid_keeps_its_lines_but_labels_one_in_n(self):
        # Bogue 2 : UTM 31N, carte de 75 × 60 km dans 200 × 160 mm, pas de 1 km : 2,7 mm entre
        # deux lignes. Avant : chaque ligne étiquetée (pas 1), trait d'origine.
        frame = (480000.0, 4800000.0, 555000.0, 4860000.0)
        step, light, spacing = layout_export.grid_readability(frame, 1000.0, (200.0, 160.0), 6, 0)
        self.assertEqual(step, 5)
        self.assertTrue(light)
        self.assertAlmostEqual(spacing, 1000.0 / 75000.0 * 200.0)
        warning = layout_export.grid_warning(step, light, spacing)
        self.assertIn("2,7 mm", warning)
        self.assertIn("une ligne sur 5", warning)
        self.assertIn("trait est allégé", warning)
        # Étiquettes sur des valeurs rondes : 1, 2, 5, 10, 20…
        self.assertEqual(layout_export.grid_readability(frame, 250.0, (200.0, 160.0), 6, 0)[0], 20)

    def test_reasonable_grid_is_left_as_before(self):
        frame = (480000.0, 4800000.0, 555000.0, 4860000.0)
        for interval in (10000.0, 5000.0):
            step, light, spacing = layout_export.grid_readability(frame, interval, (200.0, 160.0), 6, 0)
            self.assertEqual((step, light), (1, False))
            self.assertIsNone(layout_export.grid_warning(step, light, spacing))
        # A3 paysage (carte de 283 × 226 mm, police de 8 points), 1 km sur 23,3 × 18,65 km : 12 mm
        # entre deux lignes, assez pour des abscisses de six chiffres ; la grille d'avant (le cas
        # de probe_layout_export.py).
        a3 = (640000.0, 6840000.0, 663300.0, 6858650.0)
        step, light, spacing = layout_export.grid_readability(a3, 1000.0, (282.8, 226.3), 8, 0)
        self.assertEqual((step, light), (1, False))
        self.assertIsNone(layout_export.grid_warning(step, light, spacing))
        # Écart suffisant pour les étiquettes, mais trait serré : allégé seul.
        self.assertEqual(
            layout_export.grid_warning(1, True, 4.2),
            "Carroyage serré pour cette carte (une ligne tous les 4,2 mm sur la page) : le pas "
            "demandé est gardé, mais le trait est allégé.",
        )

    def test_fine_graticule_labels_multiples_of_its_interval(self):
        # 0,01° sur un cadre de 0,74° × 0,54° : 2,7 mm entre deux lignes, étiquettes à 2 décimales.
        frame = (2.76, 43.33, 3.50, 43.87)
        step, light, _ = layout_export.grid_readability(frame, 0.01, (200.0, 160.0), 6, 2)
        self.assertEqual((step, light), (5, True))
        # Cadre plat (un côté nul) : l'autre axe décide, sans division par zéro.
        self.assertEqual(layout_export.grid_readability((0.0, 0.0, 0.0, 60.0), 10.0, (200.0, 160.0), 6, 0)[0], 1)

    def test_expected_items_are_the_five_plus_title(self):
        self.assertEqual(
            set(layout_export.EXPECTED_ITEMS),
            {"map", "title", "legend", "scalebar", "northarrow", "sources"},
        )



class RemoteLayersTest(unittest.TestCase):
    """Couches distantes : écartées de la carte, nommées au résultat, aucun export sans couche locale."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "1-layout.export_pdf.pdf")

    def tearDown(self):
        self.dir.cleanup()

    def test_a_remote_layer_is_left_out_and_named(self):
        backend = FakeBackend(TWO)
        backend.skipped = ["Fond OpenStreetMap"]
        (result, error), _ = run(backend, {"title": "Carte", "out": self.out})
        self.assertIsNone(error)
        self.assertEqual(result["skipped_layers"], ["Fond OpenStreetMap"])
        self.assertEqual(result["layer_count"], 2)

    def test_only_remote_layers_is_empty_and_names_them_without_file(self):
        backend = FakeBackend([])
        backend.skipped = ["Fond OSM", "Orthophotos"]
        (result, error), _ = run(backend, {"title": "Carte", "out": self.out})
        self.assertIsNone(result)
        self.assertEqual(error.code, "layout.empty")
        self.assertIn("Fond OSM, Orthophotos", error.message)
        self.assertFalse(os.path.exists(self.out))

    def test_the_source_rule_tells_remote_from_local(self):
        remote = layout_export.is_remote_source
        web = "ht" + "tps://tile.example.org/{z}/{x}/{y}.png"
        for provider, source in (
            ("wms", "crs=EPSG:3857&format=image/png&type=xyz&url=" + web),
            ("wms", "contextualWMSLegend=0&layers=x&url=" + web + "?"),
            ("wfs", "pagingEnabled='true' typename='x' url='" + web + "'"),
            ("vectortile", "type=xyz&url=" + web.replace(".png", ".pbf")),
            ("arcgismapserver", "url=" + web),
            ("arcgisfeatureserver", "url=" + web),
            ("ogr", "/vsicurl/" + web),
            ("gdal", web),
        ):
            self.assertTrue(remote(provider, source), (provider, source))
        for provider, source in (
            ("ogr", r"C:\donnees\parcelles.gpkg|layername=parcelles"),
            ("gdal", "/home/x/mnt.tif"),
            ("memory", "Point?crs=epsg:2154"),
            ("delimitedtext", "file:///C:/x/gares.csv?type=csv&xField=x"),
            ("wms", "type=xyz&url=file:///C:/tuiles/{z}/{x}/{y}.png"),
            ("vectortile", "type=mbtiles&url=C:/tuiles/fond.mbtiles"),
            ("", ""),
            (None, None),
        ):
            self.assertFalse(remote(provider, source), (provider, source))


class OutputStepTest(unittest.TestCase):
    """Reconnaissance du nom de fichier d'une sortie de Cassini (`output_step`), pour la légende."""

    def test_an_output_name_gives_its_step(self):
        self.assertEqual(layout_export.output_step("100-analysis.dissolve"), 100)
        self.assertEqual(layout_export.output_step("3-terrain.viewshed-visible"), 3)
        self.assertEqual(layout_export.OUTPUT_LABEL % 100, "Résultat de l'étape 100")

    def test_a_name_given_by_the_user_is_kept(self):
        for name in ("2024-parcelles", "Zone tampon", "100-analysis.dissolve copie", "", None):
            self.assertIsNone(layout_export.output_step(name), name)


class AtlasFramingTest(unittest.TestCase):
    """Cadrage et barre d'échelle des pages d'un atlas (bogue 4 du backlog)."""

    def test_each_side_keeps_ten_to_twenty_percent_of_the_feature(self):
        # La marge de QGIS est totale, partagée entre les deux côtés.
        side = layout_export.ATLAS_MARGIN / 2
        self.assertGreaterEqual(side, 0.10)
        self.assertLessEqual(side, 0.20)

    def test_a_tiny_feature_is_shown_at_least_at_one_to_five_thousand(self):
        self.assertEqual(layout_export.ATLAS_MIN_SCALE, 5000)

    def test_the_bar_fits_in_its_place(self):
        low, high = layout_export.ATLAS_BAR_MM
        self.assertLess(0, low)
        self.assertLess(low, high)
        self.assertLessEqual(high, 80)  # `compose` lui donne 80 mm de large

    def test_the_bar_is_refitted_on_each_page_in_metres(self):
        import types
        from unittest import mock

        core = types.ModuleType("qgis.core")
        core.Qgis = types.SimpleNamespace(
            ScaleBarSegmentSizeMode=types.SimpleNamespace(FitWidth="fit", Fixed="fixed"),
            DistanceUnit=types.SimpleNamespace(Meters="m", Kilometers="km"),
        )
        calls = {}

        class Bar:
            """Barre de doublure : chaque réglage est relevé avec ses arguments."""

            def __getattr__(self, name):
                return lambda *args: calls.__setitem__(name, args)

        with mock.patch.dict(sys.modules, {"qgis": types.ModuleType("qgis"), "qgis.core": core}):
            layout_export.fit_atlas_scalebar(Bar())
        self.assertEqual(calls["setSegmentSizeMode"], ("fit",))
        self.assertEqual(calls["setMinimumBarWidth"], (layout_export.ATLAS_BAR_MM[0],))
        self.assertEqual(calls["setMaximumBarWidth"], (layout_export.ATLAS_BAR_MM[1],))
        self.assertEqual(calls["setUnits"], ("m",))
        self.assertEqual(calls["setUnitLabel"], ("m",))


class PageFramesTest(unittest.TestCase):
    """Places des éléments par orientation (`page_frames`, bogue 5 du backlog)."""

    BEFORE = {  # places du paysage A4 d'avant le gabarit portrait
        "title": (10, 6, 277, 14),
        "header": (10, 0.8, 277, 4.8),
        "footer": (10, 205, 277, 4.6),
        "map": (10, 22, 200, 160),
        "legend": (215, 22, 72, 173),
        "scalebar": (10, 185, 80, 12),
        "arrow": (193, 24, 15, 15),
        "squares": (142, 167, 66, 14),
        "sources": (10, 198, 277, 10),
        "sources_footer": (10, 197, 277, 7.6),
    }

    def assertFramesEqual(self, actual, expected):
        self.assertEqual(set(actual) - {"font"}, set(expected))
        for key, rect in expected.items():
            for a, e in zip(actual[key], rect):
                self.assertAlmostEqual(a, e, places=2, msg=key)

    @staticmethod
    def overlap(a, b):
        return a[0] < b[0] + b[2] and b[0] < a[0] + a[2] and a[1] < b[1] + b[3] and b[1] < a[1] + a[3]

    def test_a4_landscape_keeps_the_places_of_before(self):
        for page in (None, ("a4", "landscape")):
            frames = layout_export.page_frames(page)
            self.assertFramesEqual(frames, self.BEFORE)
            self.assertEqual(frames["font"], 1)

    def test_a3_landscape_is_the_old_places_in_proportion(self):
        fx, fy = 420.0 / 297.0, 297.0 / 210.0
        expected = {k: (x * fx, y * fy, w * fx, h * fy) for k, (x, y, w, h) in self.BEFORE.items()}
        frames = layout_export.page_frames(("a3", "landscape"))
        self.assertFramesEqual(frames, expected)
        self.assertAlmostEqual(frames["font"], min(fx, fy))

    def test_a4_portrait_puts_the_map_first_and_the_legend_under_it(self):
        frames = layout_export.page_frames(("a4", "portrait"))
        width, height = 210.0, 297.0
        self.assertEqual(frames["font"], 1)
        mx, my, mw, mh = frames["map"]
        self.assertGreaterEqual(mw * mh / (width * height), 0.55)
        for key in ("legend", "scalebar"):
            self.assertGreaterEqual(frames[key][1], my + mh, key)
        for key, rect in frames.items():
            if key == "font":
                continue
            x, y, w, h = rect
            self.assertGreaterEqual(x, 0, key)
            self.assertGreaterEqual(y, 0, key)
            self.assertLessEqual(x + w, width, key)
            self.assertLessEqual(y + h, height, key)
        # Sans pied de page, puis avec : aucun chevauchement.
        for keys in (("map", "legend", "scalebar", "title", "sources"),
                     ("map", "legend", "scalebar", "title", "header", "sources_footer", "footer")):
            for i, a in enumerate(keys):
                for b in keys[i + 1:]:
                    self.assertFalse(self.overlap(frames[a], frames[b]), (a, b))
        # Flèche du nord et carrés MGRS : dans le cadre de la carte.
        for key in ("arrow", "squares"):
            x, y, w, h = frames[key]
            self.assertTrue(mx <= x and x + w <= mx + mw and my <= y and y + h <= my + mh, key)

    def test_a3_portrait_is_the_a4_portrait_in_proportion(self):
        a4 = layout_export.page_frames(("a4", "portrait"))
        a3 = layout_export.page_frames(("a3", "portrait"))
        # A3 = A4 × √2, aux arrondis des formats près : chaque axe a son facteur.
        fx, fy = 297.0 / 210.0, 420.0 / 297.0
        expected = {k: (r[0] * fx, r[1] * fy, r[2] * fx, r[3] * fy) for k, r in a4.items() if k != "font"}
        self.assertFramesEqual(a3, expected)
        self.assertAlmostEqual(a3["font"], min(fx, fy))


class LegendFitTest(unittest.TestCase):
    """Choix de l'essai qui fait tenir la légende dans sa colonne (`choose_legend_step`)."""

    @staticmethod
    def sizer(width, height):
        """Une légende de `width` × `height` mm en une colonne, texte entier, couches dépliées :
        les colonnes partagent la hauteur, la réduction joue sur les deux côtés, et replier les
        couches sur leur nom divise la hauteur par 4."""
        seen = []

        def measure(step):
            shrink, columns, collapsed = step
            seen.append(step)
            h = height * shrink / columns / (4 if collapsed else 1)
            return width * shrink * columns ** 0.5, h

        return measure, seen

    def test_a_small_legend_keeps_one_column_and_full_text(self):
        measure, seen = self.sizer(40, 80)
        self.assertEqual(layout_export.choose_legend_step(measure, 72, 173), (1.0, 1, False))
        self.assertEqual(len(seen), 1)

    def test_a_tall_legend_takes_columns_before_shrinking(self):
        measure, _ = self.sizer(30, 300)
        self.assertEqual(layout_export.choose_legend_step(measure, 72, 173), (1.0, 2, False))

    def test_layers_are_collapsed_only_when_no_full_legend_fits(self):
        measure, seen = self.sizer(30, 2000)
        step = layout_export.choose_legend_step(measure, 72, 173)
        self.assertTrue(step[2])
        full = [s for s in layout_export.LEGEND_STEPS if not s[2]]
        self.assertEqual(seen[: len(full)], full)  # chaque essai déplié avant de replier

    def test_the_chosen_step_never_overflows_when_one_fits(self):
        for height in (50, 200, 500, 1000, 2000, 4000):
            for width in (20, 40, 60):
                measure, _ = self.sizer(width, height)
                step = layout_export.choose_legend_step(measure, 72, 173)
                w, h = self.sizer(width, height)[0](step)
                fits = [s for s in layout_export.LEGEND_STEPS
                        if self.sizer(width, height)[0](s)[0] <= 72
                        and self.sizer(width, height)[0](s)[1] <= 173]
                if fits:
                    self.assertEqual(step, fits[0])
                    self.assertLessEqual(h, 173)
                    self.assertLessEqual(w, 72)

    def test_nothing_fits_leaves_the_smallest_step(self):
        measure, _ = self.sizer(500, 100000)
        self.assertEqual(
            layout_export.choose_legend_step(measure, 72, 173), layout_export.LEGEND_STEPS[-1]
        )
        self.assertEqual(layout_export.LEGEND_STEPS[-1], (0.4, 3, True))


class CollapsedNodeTest(unittest.TestCase):
    """Bogue 24 : repli de la légende, une couche à un symbole (export simple) ou entière (atlas)."""

    node = staticmethod(layout_export.collapsed_node)

    def test_the_simple_export_keeps_the_first_class_the_map_draws(self):
        self.assertEqual(self.node(["symbol", "symbol", "symbol"], [1, 2], False, False), (1, True))

    def test_the_simple_export_falls_back_to_the_first_symbol_when_the_filter_kept_none(self):
        self.assertEqual(self.node(["simple", "symbol", "symbol"], [], False, False), (1, True))

    def test_the_simple_export_skips_a_band_label_and_keeps_a_ramp_unlabelled(self):
        self.assertEqual(self.node(["simple", "other"], [0, 1], False, False), (1, False))

    def test_the_simple_export_names_a_layer_without_symbol_by_its_title(self):
        self.assertEqual(self.node(["simple"], [0], False, False), (None, False))
        self.assertEqual(self.node([], [], False, False), (None, False))

    def test_the_simple_export_says_a_color_image_by_its_name_alone(self):
        self.assertEqual(self.node(["symbol", "symbol", "symbol"], [0, 1, 2], True, False), (None, False))

    def test_an_atlas_keeps_every_node_of_a_classified_layer(self):
        # La 1re classe absente de l'emprise de départ : rien n'est réduit, chaque page trie.
        self.assertIsNone(self.node(["symbol", "symbol"], [1], False, True))
        self.assertIsNone(self.node(["symbol", "symbol"], [], False, True))

    def test_an_atlas_keeps_the_named_channels_of_a_color_image(self):
        self.assertIsNone(self.node(["symbol", "symbol", "symbol"], [0, 1, 2], True, True))

    def test_the_wrap_width_is_one_column_minus_symbol_and_margin_with_a_floor(self):
        wrap = layout_export.atlas_wrap_width
        margin = layout_export.LEGEND_WRAP_MARGIN
        self.assertAlmostEqual(wrap(72, 3, 2.8), 24 - 2.8 - margin)
        self.assertAlmostEqual(wrap(72, 1, 7), 72 - 7 - margin)
        # Les colonnes de libellés coupés, symbole et marge compris, tiennent dans le cadre.
        for columns in (1, 2, 3):
            self.assertLessEqual(columns * (wrap(72, columns, 2.8) + 2.8 + margin), 72 + 1e-9)
        # Une place trop étroite pour ses colonnes : plancher `ATLAS_WRAP_MIN` (la légende y sera
        # coupée, le cadre restant borné), jamais une largeur nulle ou négative.
        self.assertEqual(wrap(10, 3, 5), layout_export.ATLAS_WRAP_MIN)

    def test_the_atlas_pages_measured_are_all_of_them_up_to_thirty_then_evenly_spaced(self):
        sample = layout_export.atlas_sample
        self.assertEqual(sample(0), [])
        self.assertEqual(sample(3), [0, 1, 2])
        self.assertEqual(sample(30), list(range(30)))
        many = sample(1000)
        self.assertEqual(len(many), 30)
        self.assertEqual((many[0], many[-1]), (0, 999))
        self.assertEqual(many, sorted(many))
        self.assertEqual(many, sample(1000))  # toujours les mêmes pages

    def test_only_the_atlas_asks_compose_for_an_atlas_legend(self):
        # Sans QGIS, `mount_atlas` ne se joue pas : son appel de `compose` reste relu dans le source.
        import inspect

        self.assertIn("atlas=True", inspect.getsource(layout_export.mount_atlas))


class FitLegendTest(unittest.TestCase):
    """`fit_legend` joué sur des doublures de QGIS : export simple et atlas (bogue 24)."""

    class Legend:
        def __init__(self):
            self.columns, self.wraps, self.resizes, self.resize_to_contents = 1, [], [], True
            self.symbol = (7.0, 4.0)
            self.styles = {}

        def style(self, key):
            import types

            size = self.styles.setdefault(key, 10.0)
            text = types.SimpleNamespace(size=lambda: size)
            text.setSize = lambda v, key=key: self.styles.__setitem__(key, v)
            return types.SimpleNamespace(textFormat=lambda: text, setTextFormat=lambda _t: None)

        def setStyle(self, _key, _style):
            pass

        def symbolWidth(self):
            return self.symbol[0]

        def symbolHeight(self):
            return self.symbol[1]

        def setSymbolWidth(self, v):
            self.symbol = (v, self.symbol[1])

        def setSymbolHeight(self, v):
            self.symbol = (self.symbol[0], v)

        def setColumnCount(self, n):
            self.columns = n

        def setSplitLayer(self, _split):
            pass

        def setAutoWrapLinesAfter(self, mm):
            self.wraps.append((self.columns, mm))

        def setResizeToContents(self, flag):
            self.resize_to_contents = flag

        def attemptResize(self, size):
            self.resizes.append((size.w, size.h))

    def run_fit(self, heights, atlas, pages=False):
        """Légende dont la hauteur sur une colonne, texte entier, vaut `heights[page]` mm (page 0 :
        cadrage de départ) ; rend (essai, tient, légende, pages mesurées)."""
        import types
        from unittest import mock

        core = types.ModuleType("qgis.core")
        core.QgsLayoutSize = lambda w, h: types.SimpleNamespace(w=w, h=h)
        core.QgsLegendStyle = types.SimpleNamespace(Style=types.SimpleNamespace(
            Title="title", Group="group", Subgroup="subgroup", SymbolLabel="label"))
        legend = self.Legend()
        current = {"page": 0}
        seen = []

        def size(_layout, lg):
            shrink = lg.styles["label"] / 10.0
            return 40 * shrink, heights[current["page"]] * shrink / lg.columns

        def walk():
            for page in range(1, len(heights)):
                current["page"] = page
                seen.append(page)
                yield page

        with mock.patch.dict(sys.modules, {"qgis": types.ModuleType("qgis"), "qgis.core": core}), \
                mock.patch.object(layout_export, "settle_legend_filter", lambda *_: None), \
                mock.patch.object(layout_export, "legend_content_size", size), \
                mock.patch.object(layout_export, "collapse_legend", lambda *_: None):
            step, fits = layout_export.fit_legend(None, legend, 72, 173, None, atlas=atlas,
                                                  pages=walk if pages else None)
        return step, fits, legend, seen

    def test_an_atlas_is_measured_on_its_pages_not_on_the_starting_frame(self):
        # Cadrage de départ : 2 000 mm de légende ; les pages : 100 et 150 mm.
        step, fits, _, seen = self.run_fit([2000, 100, 150], atlas=True, pages=True)
        self.assertEqual(step, (1.0, 1, False))
        self.assertTrue(fits)
        self.assertEqual(sorted(set(seen)), [1, 2])
        step, _, _, _ = self.run_fit([2000, 100, 300], atlas=True, pages=True)
        self.assertEqual(step, (1.0, 2, False))  # la plus grande page décide

    def test_an_atlas_legend_frame_is_always_its_whole_place(self):
        for heights in ([100, 100], [2000, 2000], [100000, 100000]):
            _, _, legend, _ = self.run_fit(heights, atlas=True, pages=True)
            self.assertFalse(legend.resize_to_contents)
            self.assertEqual(legend.resizes[-1], (72, 173))

    def test_an_atlas_wraps_its_labels_on_several_columns_only(self):
        _, _, legend, _ = self.run_fit([1000, 1000], atlas=True, pages=True)
        # Un appel par essai, dans l'ordre de `LEGEND_STEPS` (l'essai retenu est reposé à la fin).
        for (shrink, columns, collapsed), (seen_columns, mm) in zip(layout_export.LEGEND_STEPS, legend.wraps):
            self.assertEqual(seen_columns, columns)
            if columns == 1 and not collapsed:
                self.assertEqual(mm, 0)
            else:
                self.assertGreater(mm, 0)
        self.assertEqual(legend.wraps[0], (1, 0))
        self.assertLess(legend.wraps[2][1], legend.wraps[1][1])  # 3 colonnes : plus étroit que 2
        _, _, legend, _ = self.run_fit([100, 100], atlas=True, pages=True)
        self.assertEqual(legend.wraps[-1], (1, 0))  # une colonne, texte entier : pas de retour

    def test_the_simple_export_is_unchanged(self):
        step, fits, legend, seen = self.run_fit([100, 5000], atlas=False)
        self.assertEqual((step, fits), ((1.0, 1, False), True))
        self.assertEqual((legend.wraps, legend.resize_to_contents, seen), ([], True, []))
        self.assertEqual(legend.resizes, [(40.0, 100.0)])  # le cadre suit le contenu
        _, fits, legend, _ = self.run_fit([100000], atlas=False)
        self.assertFalse(fits)
        self.assertFalse(legend.resize_to_contents)
        self.assertEqual(legend.wraps, [])


class MgrsHeaderSourcesTest(unittest.TestCase):
    """Epic 10, entrée 31 : carroyage MGRS, en-tête et pied de page, sources détaillées."""

    MGRS = {"kind": "mgrs", "interval": {"value": 1, "unit": "km"}, "epsg": 32632, "squares": ["32T KR", "32T LR"]}

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "3-layout.export_pdf.pdf")

    def tearDown(self):
        self.dir.cleanup()

    def params(self, **extra):
        return dict({"title": "Secteur de recherche", "out": self.out}, **extra)

    def test_the_mgrs_grid_goes_to_the_backend_with_the_core_squares(self):
        backend = FakeBackend(TWO)
        (result, error), _ = run(backend, self.params(grid=self.MGRS))
        self.assertIsNone(error)
        self.assertEqual(
            backend.kwargs["grid"],
            {"authid": "EPSG:32632", "interval": 1000.0, "projected": True, "mgrs": True,
             "squares": ["32T KR", "32T LR"]},
        )
        # 10 km et 100 km en mètres.
        for value, unit, metres in ((10, "km", 10000.0), (100000, "m", 100000.0)):
            backend = FakeBackend(TWO)
            grid = dict(self.MGRS, interval={"value": value, "unit": unit})
            (_, error), _ = run(backend, self.params(grid=grid))
            self.assertIsNone(error)
            self.assertEqual(backend.kwargs["grid"]["interval"], metres)

    def test_an_mgrs_grid_without_the_core_fields_or_at_another_interval_is_refused(self):
        bad = [
            {"kind": "mgrs", "interval": {"value": 1, "unit": "km"}},
            dict(self.MGRS, squares="32T LR"),
            dict(self.MGRS, epsg="32632"),
            dict(self.MGRS, interval={"value": 5, "unit": "km"}),
            dict(self.MGRS, zone="32T"),
        ]
        for grid in bad:
            backend = FakeBackend(TWO)
            (result, error), _ = run(backend, self.params(grid=grid))
            self.assertIsNone(result, grid)
            self.assertEqual(error.code, "layout.bad_params", grid)
            self.assertIsNone(backend.exported)
            self.assertFalse(os.path.exists(self.out))

    def test_the_mgrs_labels_are_a_fixed_format(self):
        # Une expression constante de QGIS, les deux chiffres du kilomètre ; aucun calcul MGRS.
        self.assertIn("@grid_number", layout_export.MGRS_LABEL_EXPRESSION)
        self.assertIn("% 100", layout_export.MGRS_LABEL_EXPRESSION)
        for word in ("square", "zone", "letter"):
            self.assertNotIn(word, layout_export.MGRS_LABEL_EXPRESSION)

    def test_header_and_footer_are_passed_as_written(self):
        backend = FakeBackend(TWO)
        (_, error), _ = run(backend, self.params(header="Document de travail", footer="Bureau Lac et Monts — confidentiel"))
        self.assertIsNone(error)
        self.assertEqual(backend.kwargs, {"header": "Document de travail", "footer": "Bureau Lac et Monts — confidentiel"})
        backend = FakeBackend(TWO)
        (_, error), _ = run(backend, self.params(header="  Pièce n° 4  "))
        self.assertEqual(backend.kwargs["header"], "  Pièce n° 4  ")

    def test_a_long_or_multiline_margin_text_is_refused(self):
        for extra in ({"header": "x" * 121}, {"footer": "deux\nlignes"}, {"header": "  "}, {"footer": 3},
                      {"header": "a\u2028b"}, {"footer": "a\tb"}):
            backend = FakeBackend(TWO)
            (result, error), _ = run(backend, self.params(**extra))
            self.assertEqual(error.code, "layout.bad_params", extra)
            self.assertIsNone(backend.exported)
        backend = FakeBackend(TWO)
        (_, error), _ = run(backend, self.params(header="é" * 120))
        self.assertIsNone(error)

    def test_source_details_give_resolution_and_date_with_their_origin(self):
        project = os.path.join(self.dir.name, "projet")
        layers = [
            FakeLayer("m", os.path.join(project, "mnt", "mnt_5m.tif"), (0.0, 0.0, 10.0, 10.0)),
            FakeLayer("c", os.path.join(project, "communes.gpkg") + "|layername=communes", (0.0, 0.0, 5.0, 5.0)),
            FakeLayer("p", os.path.join(project, "projet.cassini", "1-terrain.slope.tif"), (0.0, 0.0, 10.0, 10.0)),
            FakeLayer("z", os.path.join(project, "zonage.shp"), (0.0, 0.0, 5.0, 5.0)),
        ]
        backend = FakeBackend(layers)
        backend.project_folder, backend.project_stem = project, "projet"
        backend.resolutions = {"m": 5.0, "p": 5.0}
        backend.metadata_dates = {"z": "2024-05-01"}
        backend.file_dates = {
            os.path.join(project, "mnt", "mnt_5m.tif"): "2025-03-14",
            os.path.join(project, "communes.gpkg"): "2026-10-15",
            os.path.join(project, "projet.cassini", "1-terrain.slope.tif"): "2026-11-10",
            os.path.join(project, "zonage.shp"): "2026-01-02",
        }
        (result, error), _ = run(backend, self.params())
        self.assertIsNone(error)
        self.assertEqual(result["sources"], ["mnt_5m.tif", "communes.gpkg", "1-terrain.slope.tif", "zonage.shp"])
        self.assertEqual(result["source_details"], [
            {"source": "mnt_5m.tif", "resolution": {"value": 5.0, "unit": "m"}, "date": "2025-03-14", "date_origin": "file"},
            {"source": "communes.gpkg", "resolution": None, "date": "2026-10-15", "date_origin": "file"},
            # Sortie de Cassini, réécrite au rejeu : pas de date (P3).
            {"source": "1-terrain.slope.tif", "resolution": {"value": 5.0, "unit": "m"}, "date": None, "date_origin": None},
            # Les métadonnées priment sur la date du fichier.
            {"source": "zonage.shp", "resolution": None, "date": "2024-05-01", "date_origin": "metadata"},
        ])
        sources_text = backend.exported[2]
        self.assertEqual(
            sources_text,
            "Sources : mnt_5m.tif (5 m, fichier du 2025-03-14), communes.gpkg (fichier du 2026-10-15), "
            "1-terrain.slope.tif (5 m), zonage.shp (données du 2024-05-01)",
        )
        self.assertNotIn(self.dir.name, sources_text)

    def test_a_csv_uri_gives_its_decoded_file_path(self):
        self.assertEqual(
            layout_export._file_path("file:///C:/Mes%20donn%C3%A9es/gares.csv?type=csv&xField=X"),
            "C:/Mes données/gares.csv",
        )
        self.assertEqual(layout_export._file_path("file:///home/x/gares.csv?type=csv"), "/home/x/gares.csv")
        self.assertEqual(layout_export._file_path("/d/communes.gpkg|layername=communes"), "/d/communes.gpkg")
        self.assertIsNone(layout_export._file_path("memory?geometry=Point"))

    def test_a_decimal_resolution_is_written_with_a_comma(self):
        self.assertEqual(layout_export._metres_text(0.5), "0,5 m")
        self.assertEqual(layout_export._metres_text(25.0), "25 m")
        self.assertEqual(layout_export._metres_text(1.25), "1,25 m")


# ---- Entrée 7.9 : le résultat d'un plan mis en évidence ----

STYLE = {"kind": "single", "fill": "#c2187a", "stroke": "#3d0026", "width_mm": 0.5}


def plan_layers():
    """Projet après le plan de démo : couches de l'utilisateur, trois intermédiaires, le résultat."""
    return [
        FakeLayer("A", "/p/p.cassini/1-analysis.select_by_attribute.gpkg", (0.0, 0.0, 100.0, 100.0)),
        FakeLayer("B", "/p/p.cassini/2-analysis.buffer.gpkg", (10.0, 10.0, 30.0, 30.0)),
        FakeLayer("C", "/p/p.cassini/3-analysis.intersect.gpkg", (0.0, 0.0, 90.0, 90.0)),
        FakeLayer("D", "/p/p.cassini/4-analysis.intersect.gpkg", (20.0, 20.0, 40.0, 30.0)),
        FakeLayer("plu", "/d/plu.gpkg", (0.0, 0.0, 1000.0, 1000.0)),
        FakeLayer("routes", "/d/routes.shp", (0.0, 0.0, 1000.0, 1000.0)),
    ]


def demo_focus(**changes):
    focus = {"results": [{"layer_id": "D", "label": "Parcelles constructibles", "style": dict(STYLE)}],
             "hidden": ["A", "B", "C"], "frame": ["D"], "framed_on": "results", "hide_band_labels": True}
    focus.update(changes)
    return focus


class FocusTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "5-layout.export_pdf.pdf")

    def tearDown(self):
        self.dir.cleanup()

    def test_the_result_leads_the_intermediates_are_gone_and_the_map_is_framed_on_it(self):
        backend = FakeBackend(plan_layers())
        before = [(layer.lid, layer.source, layer.box) for layer in backend.layers]
        (result, error), _ = run(backend, {"title": "Carte", "out": self.out, "focus": demo_focus()})
        self.assertIsNone(error)
        layers, _, sources_text, _, _, box = backend.exported
        # Résultat en tête, intermédiaires ôtés de la carte, de la légende et des sources.
        self.assertEqual([layer.lid for layer in layers], ["D", "plu", "routes"])
        self.assertEqual(result["layer_count"], 3)
        self.assertEqual(result["sources"], ["4-analysis.intersect.gpkg", "plu.gpkg", "routes.shp"])
        self.assertNotIn("buffer", sources_text)
        # Dans la ligne imprimée, le résultat est nommé par son libellé, jamais par son fichier.
        self.assertEqual(sources_text, "Sources : Parcelles constructibles, plu.gpkg, routes.shp")
        self.assertNotIn("warnings", result)
        # Cadre : le résultat seul (20, 20, 40, 30), marge de 5 % du plus grand côté (20 → 1).
        self.assertEqual(box, (19.0, 19.0, 41.0, 31.0))
        # Le fond reçoit le résultat, son libellé et son style normalisé, pour la mise en page seule.
        focus = backend.kwargs["focus"]
        self.assertTrue(focus["hide_band_labels"])
        (layer, label, style), = focus["results"]
        self.assertIs(layer, layers[0])
        self.assertEqual(label, "Parcelles constructibles")
        self.assertEqual(style["kind"], "single")
        self.assertEqual(style["symbol"]["fill"], "#c2187a")
        # Les couches du projet sont intactes : mêmes couches, même ordre, mêmes sources.
        self.assertEqual([(layer.lid, layer.source, layer.box) for layer in backend.layers], before)

    def test_without_focus_the_backend_is_called_as_before(self):
        backend = FakeBackend(plan_layers())
        (result, error), _ = run(backend, {"title": "Carte", "out": self.out})
        self.assertIsNone(error)
        self.assertNotIn("focus", backend.kwargs)
        self.assertEqual(backend.kwargs, {})
        self.assertEqual([layer.lid for layer in backend.exported[0]], ["A", "B", "C", "D", "plu", "routes"])
        self.assertEqual(result["layer_count"], 6)

    def test_an_absent_or_unchecked_layer_is_ignored(self):
        layers = [layer for layer in plan_layers() if layer.lid not in ("D", "B")]
        backend = FakeBackend(layers)
        (result, error), _ = run(backend, {"title": "Carte", "out": self.out, "focus": demo_focus()})
        self.assertIsNone(error)
        self.assertEqual([layer.lid for layer in backend.exported[0]], ["plu", "routes"])
        self.assertEqual(backend.kwargs["focus"]["results"], [])
        # Aucune couche du cadre visible : le cadrage d'avant (les vecteurs visibles).
        self.assertEqual(backend.exported[5], (-50.0, -50.0, 1050.0, 1050.0))

    def test_an_empty_result_is_framed_on_the_input_layers(self):
        layers = plan_layers()[:3] + [FakeLayer("D", "/p/p.cassini/4-analysis.intersect.gpkg", None)] + [
            FakeLayer("plu", "/d/plu.gpkg", (0.0, 0.0, 200.0, 100.0)),
            FakeLayer("routes", "/d/routes.shp", (0.0, 0.0, 1000.0, 1000.0)),
        ]
        backend = FakeBackend(layers)
        focus = demo_focus(frame=["plu"], framed_on="inputs")
        (_, error), _ = run(backend, {"title": "Carte", "out": self.out, "focus": focus})
        self.assertIsNone(error)
        self.assertEqual(backend.exported[5], (-10.0, -10.0, 210.0, 110.0))

    def test_several_results_lead_in_the_order_given(self):
        backend = FakeBackend(plan_layers())
        focus = demo_focus(results=[
            {"layer_id": "B", "label": "Tampon — gares", "style": dict(STYLE)},
            {"layer_id": "D", "label": "Intersection — parcelles"},
        ], hidden=["A", "C"], frame=["B", "D"])
        (_, error), _ = run(backend, {"title": "Carte", "out": self.out, "focus": focus})
        self.assertIsNone(error)
        self.assertEqual([layer.lid for layer in backend.exported[0]], ["B", "D", "plu", "routes"])
        labels = [(layer.lid, label, style is None) for layer, label, style in backend.kwargs["focus"]["results"]]
        self.assertEqual(labels, [("B", "Tampon — gares", False), ("D", "Intersection — parcelles", True)])
        self.assertEqual(backend.exported[5], (8.5, 8.5, 41.5, 31.5))

    def test_with_a_scale_the_centre_does_not_move(self):
        backend = FakeBackend(plan_layers(), center=(500.0, 500.0))
        params = {"title": "Carte", "out": self.out, "scale": 25000, "focus": demo_focus()}
        (result, error), _ = run(backend, params)
        self.assertIsNone(error)
        self.assertEqual(result["center"], {"x": 500.0, "y": 500.0, "epsg": 2154})
        self.assertEqual(backend.exported[5], (499.0, 499.0, 501.0, 501.0))

    def test_a_raster_result_sits_above_the_user_rasters_below_the_vectors(self):
        layers = plan_layers() + [
            FakeLayer("R", "/p/p.cassini/6-terrain.slope.tif", (0.0, 0.0, 50.0, 50.0)),
            FakeLayer("mnt", "/d/mnt.tif", (0.0, 0.0, 2000.0, 2000.0)),
        ]
        backend = FakeBackend(layers)
        focus = demo_focus(results=[{"layer_id": "R", "label": "Pentes"},
                                    {"layer_id": "D", "label": "Parcelles", "style": dict(STYLE)}])
        (_, error), _ = run(backend, {"title": "Carte", "out": self.out, "focus": focus})
        self.assertIsNone(error)
        self.assertEqual([layer.lid for layer in backend.exported[0]], ["D", "plu", "routes", "R", "mnt"])
        # Sans raster de l'utilisateur, le résultat raster va en bas.
        backend = FakeBackend(layers[:-1])
        (_, error), _ = run(backend, {"title": "Carte", "out": self.out, "focus": focus})
        self.assertEqual([layer.lid for layer in backend.exported[0]], ["D", "plu", "routes", "R"])

    def test_the_former_framing_counts_the_layers_before_hiding(self):
        # Rien du cadre n'est visible : le cadrage d'avant 7.9, intermédiaires compris.
        layers = [FakeLayer("A", "/p/p.cassini/1-a.gpkg", (-100.0, -100.0, 100.0, 100.0)),
                  FakeLayer("plu", "/d/plu.gpkg", (0.0, 0.0, 10.0, 10.0))]
        backend = FakeBackend(layers)
        focus = demo_focus(hidden=["A"], frame=[], framed_on="visible_layers")
        (_, error), _ = run(backend, {"title": "Carte", "out": self.out, "focus": focus})
        self.assertIsNone(error)
        self.assertEqual([layer.lid for layer in backend.exported[0]], ["plu"])
        self.assertEqual(backend.exported[5], (-110.0, -110.0, 110.0, 110.0))

    def test_a_clone_that_fails_is_reported_to_the_core(self):
        backend = FakeBackend(plan_layers())
        backend.warnings = [layout_export.CLONE_FAILED % "Parcelles constructibles"]
        (result, error), _ = run(backend, {"title": "Carte", "out": self.out, "focus": demo_focus()})
        self.assertIsNone(error)
        self.assertEqual(result["warnings"], [layout_export.CLONE_FAILED % "Parcelles constructibles"])

    def test_an_invalid_focus_is_refused_without_file(self):
        for bad in (
            "D",
            [],
            {"hidden": [], "framed_on": "results"},
            demo_focus(framed_on="partout"),
            demo_focus(hidden="A"),
            demo_focus(frame=[3]),
            demo_focus(hide_band_labels="oui"),
            demo_focus(colour="red"),
            demo_focus(results=[{"layer_id": "D"}]),
            demo_focus(results=[{"layer_id": "D", "label": "  "}]),
            demo_focus(results=[{"layer_id": "D", "label": "x", "n": 1}]),
            demo_focus(results=[{"layer_id": "D", "label": "x", "style": {"kind": "single"}}]),
            demo_focus(results=[{"layer_id": "D", "label": "x", "style": {"kind": "hillshade"}}]),
            demo_focus(results="D"),
            demo_focus(results=[{"layer_id": "D", "label": "x"}, {"layer_id": "D", "label": "y"}]),
        ):
            backend = FakeBackend(plan_layers())
            (result, error), _ = run(backend, {"title": "Carte", "out": self.out, "focus": bad})
            self.assertIsNone(result, bad)
            self.assertEqual(error.code, "layout.bad_params", bad)
            self.assertIsNone(backend.exported)
        self.assertFalse(os.path.exists(self.out))



class SourcesFitTest(unittest.TestCase):
    """Bogue 9 : la ligne des sources se coupe en entrées et s'abrège en « … et N autres »."""

    def test_split_keeps_the_details_in_parentheses(self):
        text = "Sources : mnt.tif (5 m, fichier du 2025-03-14), gares.gpkg, a (b, c), d.shp"
        self.assertEqual(
            layout_export.split_sources(text),
            ["mnt.tif (5 m, fichier du 2025-03-14)", "gares.gpkg", "a (b, c)", "d.shp"],
        )
        self.assertEqual(layout_export.split_sources("Sources : couches du projet (hors fichier)"),
                         ["couches du projet (hors fichier)"])
        self.assertIsNone(layout_export.split_sources("autre chose"))

    def test_abridged_sources_says_how_many_are_left_out(self):
        entries = ["a.gpkg", "b.gpkg", "c.gpkg", "d.gpkg"]
        self.assertEqual(layout_export.abridged_sources(entries, 2), "Sources : a.gpkg, b.gpkg … et 2 autres")
        self.assertEqual(layout_export.abridged_sources(entries, 4), "Sources : a.gpkg, b.gpkg, c.gpkg, d.gpkg")
        self.assertEqual(layout_export.abridged_sources(entries, 3), "Sources : a.gpkg, b.gpkg, c.gpkg … et 1 autre")
        self.assertEqual(layout_export.abridged_sources(entries, 0), "Sources : 4 (liste trop longue pour la page)")

    def test_longest_fitting(self):
        for limit in range(0, 12):
            self.assertEqual(layout_export.longest_fitting(10, lambda k: k <= limit), min(limit, 10))
        self.assertEqual(layout_export.longest_fitting(0, lambda k: True), 0)

    def test_wrap_words_cuts_at_spaces(self):
        wrap = layout_export.wrap_words
        self.assertEqual(wrap("aa bb cc", 5, len), ["aa bb", "cc"])
        self.assertEqual(wrap("aa bb cc", 100, len), ["aa bb cc"])
        self.assertEqual(wrap("tres-long-mot x", 3, len), ["tres-long-mot", "x"])


class SoftOutputsTest(unittest.TestCase):
    """Sorties opaques d'un projet d'avant, éclaircies sur la page seule (bogue 23)."""

    OUT = "100-analysis.count_points_in_polygon"

    def rule(self, *entries):
        return layout_export.soft_outputs(list(entries))

    def test_an_opaque_output_above_the_points_goes_under_them_softened(self):
        self.assertEqual(
            self.rule(("polygon", self.OUT, True, False), ("point", "gares", False, False)), ([1, 0], [0])
        )
        # Sous la plus basse couche de points ou de lignes, au-dessus du reste, dans son ordre.
        order, softened = self.rule(
            ("polygon", "100-analysis.count_points_in_polygon", True, False),
            ("point", "gares", False, False),
            ("polygon", "101-analysis.buffer", True, False),
            ("line", "routes", False, False),
            ("polygon", "parcelles", True, False),
            ("raster", "mnt", False, False),
        )
        self.assertEqual((order, softened), ([1, 3, 0, 2, 4, 5], [0, 2]))

    def test_an_output_never_goes_under_a_surface(self):
        # Polygone plein de l'utilisateur entre les points et les lignes : la sortie s'arrête
        # au-dessus de lui, sinon il la cacherait.
        self.assertEqual(
            self.rule(("polygon", self.OUT, True, False), ("point", "gares", False, False),
                      ("polygon", "communes", True, False), ("line", "routes", False, False)),
            ([1, 0, 2, 3], [0]),
        )
        # De même au-dessus d'un raster.
        self.assertEqual(
            self.rule(("polygon", self.OUT, True, False), ("point", "gares", False, False),
                      ("raster", "ortho", False, False), ("line", "routes", False, False)),
            ([1, 0, 2, 3], [0]),
        )
        # Sans point ni ligne passé : à sa place, éclaircie.
        self.assertEqual(
            self.rule(("polygon", self.OUT, True, False), ("polygon", "communes", True, False),
                      ("point", "gares", False, False)),
            ([0, 1, 2], [0]),
        )
        # Rien dessous que des points, des lignes et des tableaux : en bas.
        self.assertEqual(
            self.rule(("polygon", self.OUT, True, False), ("point", "gares", False, False),
                      ("none", "prix", False, False)),
            ([1, 2, 0], [0]),
        )

    def test_what_is_left_alone(self):
        unchanged = ([0, 1], [])
        # Déjà éclaircie, ou stylée (dégradé, catégories) : `plein` faux.
        self.assertEqual(self.rule(("polygon", self.OUT, False, False), ("point", "gares", False, False)), unchanged)
        # Résultat du plan (`focus`) : la règle 7.9 vaut.
        self.assertEqual(self.rule(("polygon", self.OUT, True, True), ("point", "gares", False, False)), unchanged)
        # Couche de l'utilisateur pleine.
        self.assertEqual(self.rule(("polygon", "parcelles", True, False), ("point", "gares", False, False)), unchanged)
        # Déjà sous les points, ou sans point ni ligne dessiné.
        self.assertEqual(self.rule(("point", "gares", False, False), ("polygon", self.OUT, True, False)), unchanged)
        self.assertEqual(self.rule(("polygon", self.OUT, True, False), ("raster", "mnt", False, False)), unchanged)
        self.assertEqual(self.rule(("polygon", self.OUT, True, False), ("none", "prix", False, False)), unchanged)
        self.assertEqual(self.rule(), ([], []))

    def test_the_rule_is_applied_to_the_page_only_and_not_in_an_atlas(self):
        import inspect

        source = inspect.getsource(layout_export.LayoutBackend.compose)
        self.assertIn("soft_outputs(entries)", source)
        self.assertIn("if ramp_clones:", source)
        self.assertNotIn("addMapLayer", source)


class RampDecimalsTest(unittest.TestCase):
    """Bogue 10 : les bornes d'une rampe s'écrivent avec deux chiffres significatifs sur l'écart."""

    def test_ramp_decimals(self):
        d = layout_export.ramp_decimals
        self.assertEqual(d(-29.654203, 1326.349731), 0)  # MNT : « 1 326 »
        self.assertEqual(d(0, 25), 0)
        self.assertEqual(d(0, 1), 1)
        self.assertEqual(d(0.12, 0.85), 2)
        self.assertEqual(d(0, 0.00001), 4)  # au plus 4
        self.assertEqual(d(5, 5), 0)  # rampe plate



class BandLabelTest(unittest.TestCase):
    """Bogue 15 : aucun intitulé de bande de QGIS (« Band 1 (Gray) ») dans la légende."""

    def fake_core(self, calls):
        import types

        core = types.ModuleType("qgis.core")

        class QgsRasterLayer:
            def __init__(self, first_label=None, renderer=None):
                self.first_label, self._renderer = first_label, renderer

            def customProperty(self, key):
                return self.first_label if key == layout_export.LEGEND_FIRST_LABEL else None

            def renderer(self):
                return self._renderer

        class QgsSimpleLegendNode:
            pass

        class QgsMapLayerLegendUtils:
            @staticmethod
            def hasLegendNodeOrder(node):
                return node.order is not None

            @staticmethod
            def legendNodeOrder(node):
                return node.order

            @staticmethod
            def setLegendNodeOrder(node, order):
                calls.append(("order", list(order)))

            @staticmethod
            def setLegendNodeUserLabel(node, index, text):
                calls.append(("label", index, text))

        core.QgsRasterLayer = QgsRasterLayer
        core.QgsSimpleLegendNode = QgsSimpleLegendNode
        core.QgsMapLayerLegendUtils = QgsMapLayerLegendUtils
        return core

    def run_hide(self, nodes, layer=None, order=None, first_label=None):
        import types
        from unittest import mock

        calls = []
        core = self.fake_core(calls)
        node = type("Node", (), {"order": order})()

        class Model:
            def layerLegendNodes(self, _node):
                return [core.QgsSimpleLegendNode() if n == "simple" else object() for n in nodes]

            def layerOriginalLegendNodes(self, _node):
                return self.layerLegendNodes(_node)

            def refreshLayerLegend(self, _node):
                calls.append(("refresh",))

        if layer is None:
            layer = core.QgsRasterLayer(first_label)
        with mock.patch.dict(sys.modules, {"qgis": types.ModuleType("qgis"), "qgis.core": core}):
            layout_export.hide_band_label(Model(), node, layer)
        return calls

    def test_the_band_label_of_a_single_band_raster_is_removed_and_its_ramp_kept(self):
        self.assertEqual(self.run_hide(["simple", "ramp"]), [("order", [1]), ("refresh",)])

    def test_an_order_already_set_keeps_its_indices(self):
        self.assertEqual(self.run_hide(["simple", "ramp", "ramp"], order=[2, 0, 1]), [("order", [0, 1]), ("refresh",)])

    def test_a_place_in_the_current_order_is_turned_into_its_original_index(self):
        import types
        from unittest import mock

        core = self.fake_core([])
        index = layout_export.legend_node_index
        with mock.patch.dict(sys.modules, {"qgis": types.ModuleType("qgis"), "qgis.core": core}):
            unordered = type("Node", (), {"order": None})()
            self.assertEqual(index(unordered, 0), 0)
            self.assertEqual(index(unordered, 2), 2)
            ordered = type("Node", (), {"order": [1]})()  # intitulé de bande ôté
            self.assertEqual(index(ordered, 0), 1)
            self.assertEqual(index(ordered, 5), 5)  # hors de l'ordre : laissé tel quel

    def test_the_channels_of_a_color_image_are_named_on_its_legend_node(self):
        import types
        from unittest import mock

        calls = []
        core = self.fake_core(calls)
        renderer = types.SimpleNamespace(redBand=lambda: 1, greenBand=lambda: 2, blueBand=lambda: 3)

        class Model:
            def __init__(self, count):
                self.count = count

            def layerOriginalLegendNodes(self, _node):
                return [object()] * self.count

            def refreshLayerLegend(self, _node):
                calls.append(("refresh",))

        layer = core.QgsRasterLayer(renderer=renderer)
        with mock.patch.dict(sys.modules, {"qgis": types.ModuleType("qgis"), "qgis.core": core}), \
                mock.patch.object(layout_export, "is_color_image", lambda _layer: True):
            layout_export.name_color_bands(Model(3), type("Node", (), {"order": None})(), layer)
            self.assertEqual(calls, [("label", 0, "Rouge"), ("label", 1, "Vert"), ("label", 2, "Bleu"), ("refresh",)])
            del calls[:]
            layout_export.name_color_bands(Model(2), type("Node", (), {"order": None})(), layer)
            layout_export.name_color_bands(Model(3), type("Node", (), {"order": [0]})(), layer)
            self.assertEqual(calls, [])

    def test_a_label_set_by_cassini_a_lone_node_or_a_vector_is_kept(self):
        self.assertEqual(self.run_hide(["simple", "ramp"], first_label="Altitude (m)"), [])
        self.assertEqual(self.run_hide(["simple"]), [])
        self.assertEqual(self.run_hide(["symbol", "symbol"]), [])
        self.assertEqual(self.run_hide(["simple", "ramp"], layer=object()), [])

    def test_the_channels_of_a_color_image_are_named(self):
        self.assertEqual(layout_export.color_band_labels(1, 2, 3), ["Rouge", "Vert", "Bleu"])
        self.assertEqual(layout_export.color_band_labels(4, 3, 2), ["Rouge", "Vert", "Bleu"])
        self.assertEqual(layout_export.color_band_labels(1, -1, 3), ["Rouge", "Bleu"])
        self.assertEqual(layout_export.color_band_labels(-1, -1, -1), [])

    def test_the_legend_hides_band_labels_with_or_without_focus(self):
        import inspect

        source = inspect.getsource(layout_export.LayoutBackend.compose)
        self.assertNotIn("hide_bands", source)
        self.assertIn("hide_band_label(legend.model(), node, layer)", source)
        self.assertIn("name_color_bands(legend.model(), node, layer)", source)


if __name__ == "__main__":
    unittest.main()

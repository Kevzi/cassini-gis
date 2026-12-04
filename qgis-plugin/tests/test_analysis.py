"""Tests sans QGIS de l'exécuteur générique des analyses : fond en doublure."""

import json
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "cassini_qgis"))

import analysis  # noqa: E402
import form  # noqa: E402
import gestures  # noqa: E402


class FakeLayer:
    def __init__(self, lid, name="gares", crs="EPSG:2154", vector=True, metric=True, count=8, fields=("zone", "pop"), geometry="Point", multi=False):
        self.lid, self.name, self.crs, self.vector, self.metric, self.count = lid, name, crs, vector, metric, count
        self.fields = [(f, "String") for f in fields]
        self.geometry = geometry
        self.multi = multi


class FakeHandle:
    def __init__(self):
        self.cancelled = False

    def cancel(self):
        self.cancelled = True


class FakeMounted:
    """Mise en page d'atlas montée par le fond : `removed` dit qu'elle a été retirée du projet."""

    def __init__(self, coverage, title, label_field):
        self.coverage, self.title, self.label_field = coverage, title, label_field
        self.name = "cassini-atlas-test"
        self.layers = [FakeLayer("fond", name="fond"), FakeLayer("gares")]
        self.skipped = ["Fond OSM"]
        self.names = ["fond.gpkg", "gares.gpkg"]
        self.page_count = 3
        self.removed = 0

    def remove(self):
        self.removed += 1


class FakeBackend:
    """`run_algorithm` garde l'appel ; le test appelle `finished` quand il veut."""

    def __init__(self, layers=(), write=True, loaded_count=8, loadable=True, loaded_crs="EPSG:2154"):
        self.items = {l.lid: l for l in layers}
        self.loaded_crs, self.known, self.known_calls = loaded_crs, {2154, 4326, 32631, 32632}, []
        self.calls, self.handle, self.finished = [], FakeHandle(), None
        self.write, self.loaded_count, self.loadable = write, loaded_count, loadable
        self.pairs, self.counts_call, self.sums = [], None, {}
        self.near, self.near_call, self.temporary_count = True, None, 1
        self.near_work, self.transform_call = None, None
        self.encodings, self.driver = [], None
        self.nulls, self.null_call = 0, None
        self.numbers, self.numbers_call = [], None  # (étiquette, nombre) lus sur la couche produite
        self.table, self.table_call = (["cat", "count"], [], 0), None  # tableau écrit : (colonnes, lignes, total)
        self.out_fields = None  # champs des couches temporaire et produite, quand un test les fixe
        self.missing_algorithms = set()  # algorithmes absents du registre de traitement (AD-25)
        self.path_length, self.length_call = 600.0, None  # longueur lue sur la géométrie de la couche produite
        self.repeated, self.repeated_call = False, None  # champ aux valeurs vides ou en double
        self.mount_error, self.mounts = None, []  # genre `layout` : refus du montage, mises en page montées
        self.fid_drops = []  # couches temporaires passées à `drop_repeated_fid`, dans l'ordre (bogue 21)
        self.fid_answer = False  # réponse de `drop_repeated_fid` : None = fid répété dont le retrait est refusé

    def algorithm_exists(self, algorithm_id):
        return algorithm_id not in self.missing_algorithms

    def qgis_version(self):
        return "3.44.1-Test"

    def layer(self, layer_id):
        return self.items.get(layer_id)

    def is_vector(self, layer):
        return layer.vector

    def crs_is_metric(self, layer):
        return layer.metric

    def crs_is_known(self, epsg):
        self.known_calls.append(epsg)
        return epsg in self.known

    def epsg_is_metric(self, epsg):
        return epsg in (2154, 32631, 32632)

    def name_of(self, layer):
        return layer.name

    def crs_of(self, layer):
        return layer.crs

    def id_of(self, layer):
        return layer.lid

    def feature_count(self, layer):
        return layer.count

    def fields_of(self, layer):
        return layer.fields

    def geometry_of(self, layer):
        return layer.geometry

    def is_multipart(self, layer):
        return layer.multi

    def has_repeated_values(self, layer, field):
        self.repeated_call = (layer.lid, field)
        return self.repeated

    def counts_of(self, layer, count_field, label_field, limit, weight_field=None):
        self.counts_call = (count_field, label_field, limit, weight_field)
        triples = [(label, n, (self.sums.get(label, 0.0) if weight_field else None)) for label, n in self.pairs[:limit]]
        return triples, len(self.pairs) > limit

    def null_count(self, layer, field):
        self.null_call = (layer.lid, field)
        return self.nulls

    def numbers_of(self, layer, field, label_field, limit):
        self.numbers_call = (layer.lid, field, label_field, limit)
        return self.numbers[:limit], len(self.numbers) > limit

    def total_length(self, layer):
        self.length_call = layer.lid
        return self.path_length

    def table_rows(self, path, limit):
        header, rows, total = self.table
        self.table_call = (path, limit)
        return header, rows[:limit], total

    def has_feature_near(self, layer, x, y, epsg, radius, work_epsg=None):
        self.near_call = (layer.lid, x, y, epsg, radius)
        self.near_work = work_epsg
        return self.near

    def mount_atlas(self, coverage, title, label_field=None):
        if self.mount_error is not None:
            raise self.mount_error
        mounted = FakeMounted(coverage, title, label_field)
        self.mounts.append(mounted)
        return mounted

    def transform_point(self, x, y, epsg, target_epsg):
        self.transform_call = (x, y, epsg, target_epsg)
        return x + 1000.0, y + 2000.0  # valeur de test, reconnaissable

    def temporary_layer(self, handle, reference):
        extra = {} if self.out_fields is None else {"fields": self.out_fields}
        return FakeLayer(reference, "temporaire", count=self.temporary_count, **extra)

    def drop_repeated_fid(self, layer):
        self.fid_drops.append(layer.lid)
        return self.fid_answer

    def run_algorithm(self, algorithm_id, parameters, finished, previous=None, encoding=None):
        self.calls.append((algorithm_id, dict(parameters)))
        self.encodings.append(encoding)
        self.finished = finished
        self.handle = FakeHandle()
        out = parameters.get("OUTPUT", parameters.get("OUTPUT_LINES"))
        if self.write and out != "TEMPORARY_OUTPUT":
            with open(out, "wb") as f:
                f.write(b"x")
        return self.handle

    _DRIVERS = {".gpkg": "GPKG", ".shp": "ESRI Shapefile", ".geojson": "GeoJSON"}

    def read_written(self, path):
        self.counted = path
        if not self.loadable or not os.path.exists(path):
            return None
        return self.loaded_count, self.driver or self._DRIVERS.get(os.path.splitext(path)[1])

    def load_output(self, path, name):
        self.loaded = path
        self.loaded_name = name
        if not self.loadable:
            return None
        extra = {} if self.out_fields is None else {"fields": self.out_fields}
        return FakeLayer("out_1", name, self.loaded_crs, count=self.loaded_count, **extra)

    def apply_default_style(self, layer, raw):
        # Le vrai fond ne lève jamais : un style refusé garde le rendu d'avant (bogue 13).
        self.styled = (layer.lid, raw)
        return True


def start(entry, backend, params):
    queue, calls = [], []
    g = analysis.ProcessingGesture(entry, backend, queue.append)
    g.start(params, lambda result=None, error=None: calls.append((result, error)))
    assert calls == []  # asynchrone : rien avant l'ordonnanceur
    while queue:
        queue.pop(0)()
    return g, calls


class RepeatedFidTest(unittest.TestCase):
    """Bogue 21 : une couche temporaire dont le champ `fid` a des valeurs répétées perd ce champ avant
    l'étape suivante, sinon l'écriture du GeoPackage final échoue (« UNIQUE constraint failed: fid »)."""

    @staticmethod
    def values(table):
        return lambda name: iter(table[name])

    # -- la règle de décision, sans QGIS --------------------------------------------------------
    def test_a_repeated_fid_is_dropped(self):
        self.assertEqual(analysis.fid_to_drop(["fid", "nom"], self.values({"fid": [1, 1, 2, 2]})), "fid")

    def test_unique_fids_are_kept(self):
        self.assertIsNone(analysis.fid_to_drop(["fid", "nom"], self.values({"fid": [1, 2, 3]})))

    def test_a_layer_without_fid_is_left_alone(self):
        def never(name):
            raise AssertionError("aucune valeur à lire sans champ fid")

        self.assertIsNone(analysis.fid_to_drop(["nom", "pop"], never))
        self.assertIsNone(analysis.fid_to_drop([], never))

    def test_the_name_is_compared_without_case(self):
        self.assertEqual(analysis.fid_to_drop(["nom", "FID"], self.values({"FID": [4, 4]})), "FID")

    def test_null_values_do_not_count_as_repeats(self):
        # Un fid nul est numéroté à l'écriture : seules les valeurs réelles répétées gênent.
        self.assertIsNone(analysis.fid_to_drop(["fid"], self.values({"fid": [None, None, 1]})))

    def test_a_qgis_null_becomes_none(self):
        # Sous PyQt5, un attribut NULL revient en QVariant nul, pas en None.
        class Null:
            def isNull(self):
                return True

        class Value:
            def isNull(self):
                return False

        value = Value()
        self.assertIsNone(analysis.null_to_none(None))
        self.assertIsNone(analysis.null_to_none(Null()))
        self.assertIs(analysis.null_to_none(value), value)
        self.assertEqual(analysis.null_to_none(3), 3)
        nulls = [analysis.null_to_none(v) for v in (Null(), Null(), 1)]
        self.assertIsNone(analysis.fid_to_drop(["fid"], lambda name: iter(nulls)))

    def test_a_refused_removal_stops_the_chain_with_a_clear_error(self):
        b = FakeBackend([FakeLayer("w", crs="EPSG:4326", metric=False)])
        b.fid_answer = None
        with tempfile.TemporaryDirectory() as d:
            params = {"layer_id": "w", "work_epsg": 2154, "distance": {"value": 500, "unit": "m"}, "out": os.path.join(d, "1-analysis.buffer.gpkg")}
            _, calls = start(analysis.ALGORITHMS["analysis.buffer"], b, params)
            b.finished(True, {"OUTPUT": "reprojetee"})
        result, error = calls[0]
        self.assertIsNone(result)
        self.assertEqual(error.code, analysis.FAILED)
        self.assertIn("fid en double", error.message)
        self.assertEqual(len(b.calls), 1)  # l'étape suivante n'est pas lancée

    # -- la chaîne : chaque couche intermédiaire, jamais l'entrée ni la sortie finale -----------
    def test_a_one_step_chain_checks_nothing(self):
        b = FakeBackend([FakeLayer("g")])
        with tempfile.TemporaryDirectory() as d:
            _, calls = start(analysis.ALGORITHMS["analysis.buffer"], b, {"layer_id": "g", "distance": {"value": 500, "unit": "m"}, "out": os.path.join(d, "1-analysis.buffer.gpkg")})
            b.finished(True, {})
        self.assertIsNone(calls[0][1])
        self.assertEqual(b.fid_drops, [])

    def test_each_intermediate_layer_is_checked_once(self):
        b = FakeBackend([FakeLayer("c", name="chemins", geometry="Line")])
        with tempfile.TemporaryDirectory() as d:
            params = {"layer_id": "c", "tolerance": {"value": 1.0, "unit": "m"}, "out": os.path.join(d, "1-network.prepare.gpkg")}
            _, calls = start(analysis.ALGORITHMS["network.prepare"], b, params)
            for name in ("accroche", "decoupe", "sans-nulles", "final"):
                b.finished(True, {"OUTPUT": name})
        self.assertIsNone(calls[0][1])
        # Trois couches intermédiaires ; ni la couche d'entrée « c » ni la sortie finale.
        self.assertEqual(b.fid_drops, ["accroche", "decoupe", "sans-nulles"])

    def test_the_check_comes_before_the_next_step(self):
        b = FakeBackend([FakeLayer("w", crs="EPSG:4326", metric=False)])
        with tempfile.TemporaryDirectory() as d:
            params = {"layer_id": "w", "work_epsg": 2154, "distance": {"value": 500, "unit": "m"}, "out": os.path.join(d, "1-analysis.buffer.gpkg")}
            start(analysis.ALGORITHMS["analysis.buffer"], b, params)
            self.assertEqual(b.fid_drops, [])
            b.finished(True, {"OUTPUT": "reprojetee"})
            self.assertEqual(b.fid_drops, ["reprojetee"])
            self.assertEqual(b.calls[-1][1]["INPUT"].lid, "reprojetee")


class BufferTest(unittest.TestCase):
    """Tampon : quand le noyau donne `work_epsg` (couche en degrés), reprojection vers ce système
    puis `native:buffer` sur la couche temporaire ; sans lui (couche en mètres), `native:buffer`
    seul, comme avant (changement de cap du 2026-11-12, amendement RA06)."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "1-analysis.buffer.gpkg")
        self.entry = analysis.ALGORITHMS["analysis.buffer"]

    def tearDown(self):
        self.dir.cleanup()

    def params(self, **extra):
        """Paramètres tels que le noyau les dicte pour une couche en mètres : sans `work_epsg`."""
        p = {"layer_id": "g", "distance": {"value": 500, "unit": "m"}, "out": self.out}
        p.update(extra)
        return p

    def degrees(self, **extra):
        """Paramètres d'une couche en degrés : le noyau donne le système de calcul."""
        return self.params(**dict({"layer_id": "w", "work_epsg": 2154}, **extra))

    def backend(self, **kw):
        layers = [FakeLayer("g"), FakeLayer("w", crs="EPSG:4326", metric=False), FakeLayer("r", vector=False)]
        return FakeBackend(layers, **kw)

    def algorithms(self, b):
        return [algo for algo, _ in b.calls]

    def reprojected(self, b, params):
        """Lance le geste et finit la reprojection : rend le geste et ses réponses."""
        g, calls = start(self.entry, b, params)
        self.assertEqual(b.calls[0][0], "native:reprojectlayer")
        b.finished(True, {"OUTPUT": "reprojetee"})
        return g, calls

    # -- couche en mètres : le tampon seul, comme avant -------------------------------------
    def test_a_metric_layer_is_buffered_alone(self):
        # Aucune reprojection : une couche dont des entités sont des collections de géométries
        # passe comme avant (RA06).
        b = self.backend()
        g, calls = start(self.entry, b, self.params())
        self.assertEqual(self.algorithms(b), ["native:buffer"])
        algo, p = b.calls[0]
        self.assertEqual(p["INPUT"].lid, "g")
        self.assertEqual(p["DISTANCE"], 500.0)
        self.assertFalse(p["DISSOLVE"])
        self.assertEqual(p["OUTPUT"], self.out)  # exactement le fichier du noyau
        self.assertEqual(calls, [])
        b.finished(True, {})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(
            result, {"layer_id": "out_1", "name": "1-analysis.buffer", "feature_count": 8, "crs": "EPSG:2154"}
        )
        self.assertTrue(os.path.exists(self.out))
        self.assertEqual(self.algorithms(b), ["native:buffer"])

    def test_the_name_given_by_the_core_names_the_layer_and_the_result_keeps_the_stem(self):
        # Bogue 12 : la couche est posée sous le nom lisible du noyau ; `name` reste le radical.
        b = self.backend()
        named = dict(self.params(), layer_name="Zones à moins de 500 m de Gares (étape 1)")
        g, calls = start(self.entry, b, named)
        b.finished(True, {})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(result["name"], "1-analysis.buffer")
        self.assertEqual(b.loaded_name, "Zones à moins de 500 m de Gares (étape 1)")
        # Sans le champ : le radical, comme avant.
        b = self.backend()
        g, calls = start(self.entry, b, self.params())
        b.finished(True, {})
        self.assertEqual(b.loaded_name, "1-analysis.buffer")
        self.assertEqual(calls[0][0]["name"], "1-analysis.buffer")

    def test_the_default_style_given_by_the_core_is_applied_after_loading(self):
        # Bogue 13 : le style par défaut voyage dans le champ caché `layer_style` ; le geste le
        # passe tel quel au fond, sur la couche posée, et le résultat ne change pas.
        b = self.backend()
        style = {"style": {"kind": "single", "stroke": "#08519c", "fill": "#9ecae1"}}
        g, calls = start(self.entry, b, dict(self.params(), layer_style=style))
        b.finished(True, {})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(b.styled, ("out_1", style))
        self.assertEqual(
            result, {"layer_id": "out_1", "name": "1-analysis.buffer", "feature_count": 8, "crs": "EPSG:2154"}
        )
        # Sans le champ : rien n'est posé, comme avant.
        b = self.backend()
        start(self.entry, b, self.params())
        b.finished(True, {})
        self.assertFalse(hasattr(b, "styled"))

    def test_kilometers_equal_meters(self):
        b = self.backend()
        start(self.entry, b, self.params(distance={"value": 0.5, "unit": "km"}))
        self.assertEqual(b.calls[0][1]["DISTANCE"], 500.0)

    def test_dissolve(self):
        b = self.backend(loaded_count=1)
        _, calls = start(self.entry, b, self.params(dissolve=True))
        self.assertTrue(b.calls[0][1]["DISSOLVE"])
        b.finished(True, {})
        self.assertEqual(calls[0][0]["feature_count"], 1)

    def test_an_empty_layer_is_buffered(self):
        b = self.backend(loaded_count=0)
        b.items["g"].count = 0
        _, calls = start(self.entry, b, self.params())
        self.assertEqual(self.algorithms(b), ["native:buffer"])
        b.finished(True, {})
        self.assertIsNone(calls[0][1])
        self.assertEqual(calls[0][0]["feature_count"], 0)

    def test_without_work_crs_a_layer_in_degrees_is_refused_as_before(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params(layer_id="w"))
        self.assertEqual(calls[0][1].code, "analysis.crs_not_metric")
        self.assertIn("reprojetez", calls[0][1].message)
        self.assertEqual(b.calls, [])

    def test_unknown_layer(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params(layer_id="nope"))
        self.assertEqual(calls[0][1].code, "layer.not_found")
        self.assertEqual(b.calls, [])

    def test_raster_refused(self):
        _, calls = start(self.entry, self.backend(), self.params(layer_id="r"))
        self.assertEqual(calls[0][1].code, "layer.not_vector")

    def test_missing_out_refused(self):
        p = self.params()
        del p["out"]
        b = self.backend()
        _, calls = start(self.entry, b, p)
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertEqual(b.calls, [])

    def test_a_refusal_never_removes_a_file_the_gesture_did_not_write(self):
        # Un fichier déjà au nom de `out` (écrit par quelqu'un d'autre) survit à un refus.
        with open(self.out, "wb") as f:
            f.write(b"autre")
        for params in (self.params(distance={"value": 1, "unit": "mi"}), self.degrees(work_epsg=4326)):
            b = self.backend()
            _, calls = start(self.entry, b, params)
            self.assertIsNotNone(calls[0][1])
            self.assertEqual(b.calls, [])
            self.assertTrue(os.path.exists(self.out))

    def test_cancel_stops_the_task_and_leaves_no_file(self):
        b = self.backend()
        g, calls = start(self.entry, b, self.params())
        self.assertTrue(os.path.exists(self.out))
        g.cancel()
        self.assertTrue(b.handle.cancelled)
        self.assertEqual(calls, [])  # la tâche tient encore le fichier : pas de réponse
        self.assertTrue(os.path.exists(self.out))
        b.finished(False, {})  # la tâche rend la main : nettoyage puis réponse
        self.assertEqual(calls[0][1].code, "qgis.cancelled")
        self.assertFalse(os.path.exists(self.out))
        b.finished(False, {})  # un rappel de plus ne répond pas deux fois
        self.assertEqual(len(calls), 1)

    def test_cancel_after_the_answer_keeps_the_output(self):
        b = self.backend()
        g, calls = start(self.entry, b, self.params())
        b.finished(True, {})
        g.cancel()
        self.assertTrue(os.path.exists(self.out))
        self.assertEqual(len(calls), 1)

    def test_failure_after_loading_keeps_the_output(self):
        b = self.backend()
        b.feature_count = lambda layer: 1 / 0
        _, calls = start(self.entry, b, self.params())
        b.finished(True, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assertTrue(os.path.exists(self.out))

    def test_algorithm_failure_leaves_no_file(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params())
        b.finished(False, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assertFalse(os.path.exists(self.out))

    def test_unreadable_output(self):
        b = self.backend(loadable=False)
        _, calls = start(self.entry, b, self.params())
        b.finished(True, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assertFalse(os.path.exists(self.out))

    # -- couche en degrés : reprojection vers `work_epsg`, puis tampon ----------------------
    def test_a_layer_in_degrees_is_reprojected_then_buffered(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.degrees())
        algo, p = b.calls[0]
        self.assertEqual(algo, "native:reprojectlayer")
        self.assertEqual(p["INPUT"].lid, "w")
        self.assertEqual(p["TARGET_CRS"], "EPSG:2154")  # le système du noyau, jamais un choix du geste
        self.assertEqual(p["OUTPUT"], "TEMPORARY_OUTPUT")
        self.assertFalse(os.path.exists(self.out))
        self.assertEqual(calls, [])
        b.finished(True, {"OUTPUT": "reprojetee"})
        algo, p = b.calls[1]
        self.assertEqual(algo, "native:buffer")
        self.assertEqual(p["INPUT"].lid, "reprojetee")  # la couche temporaire, pas l'entrée
        self.assertEqual(p["DISTANCE"], 500.0)
        self.assertEqual(p["OUTPUT"], self.out)
        self.assertEqual(len(b.calls), 2)
        b.finished(True, {})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(result["crs"], "EPSG:2154")
        self.assertTrue(os.path.exists(self.out))

    def test_a_given_work_crs_opens_the_chain_whatever_the_layer(self):
        # Le choix est dicté par le paramètre du noyau, jamais par un calcul du geste.
        b = self.backend()
        self.reprojected(b, self.params(work_epsg=2154))
        self.assertEqual(b.calls[0][1]["INPUT"].lid, "g")
        self.assertEqual(self.algorithms(b), ["native:reprojectlayer", "native:buffer"])

    def test_dissolve_and_kilometers_after_the_reprojection(self):
        b = self.backend()
        self.reprojected(b, self.degrees(dissolve=True, distance={"value": 0.5, "unit": "km"}))
        self.assertTrue(b.calls[1][1]["DISSOLVE"])
        self.assertEqual(b.calls[1][1]["DISTANCE"], 500.0)

    def test_an_empty_reprojected_layer_is_buffered_too(self):
        b = self.backend()
        b.temporary_count = 0
        _, calls = self.reprojected(b, self.degrees())
        self.assertEqual(b.calls[1][0], "native:buffer")
        b.finished(True, {})
        self.assertIsNone(calls[0][1])

    def test_an_unknown_work_crs_is_refused(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.degrees(work_epsg=999999))
        self.assertEqual(calls[0][1].code, "data.unknown_crs")
        self.assertEqual(b.calls, [])

    def test_a_work_crs_in_degrees_is_refused(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.degrees(work_epsg=4326))
        error = calls[0][1]
        self.assertEqual(error.code, "analysis.crs_not_metric")
        self.assertIn("« gares »", error.message)
        self.assertIn("EPSG:4326", error.message)
        self.assertIn("reprojetez", error.message)
        self.assertEqual(b.calls, [])

    def test_a_bad_distance_is_refused_before_any_launch(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.degrees(distance={"value": 1, "unit": "mi"}))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertEqual(b.calls, [])

    def test_cancel_during_the_reprojection_leaves_no_file(self):
        b = self.backend()
        g, calls = start(self.entry, b, self.degrees())
        g.cancel()
        self.assertTrue(b.handle.cancelled)
        self.assertEqual(calls, [])  # la tâche tourne encore : pas de réponse
        b.finished(False, {})
        self.assertEqual(calls[0][1].code, "qgis.cancelled")
        self.assertFalse(os.path.exists(self.out))
        self.assertEqual(len(b.calls), 1)  # le tampon n'est jamais lancé
        b.finished(True, {"OUTPUT": "reprojetee"})  # un rappel de plus ne répond pas deux fois
        self.assertEqual(len(calls), 1)

    def test_cancel_during_the_buffer_after_the_reprojection(self):
        b = self.backend()
        g, calls = self.reprojected(b, self.degrees())
        g.cancel()
        b.finished(False, {})
        self.assertEqual(calls[0][1].code, "qgis.cancelled")
        self.assertFalse(os.path.exists(self.out))

    def test_a_failed_reprojection_leaves_no_file(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.degrees())
        b.finished(False, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assertEqual(len(b.calls), 1)
        self.assertFalse(os.path.exists(self.out))

    def test_a_reprojection_without_layer_fails(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.degrees())
        b.finished(True, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assertEqual(len(b.calls), 1)

    def test_unreadable_output_after_the_reprojection(self):
        b = self.backend(loadable=False)
        _, calls = self.reprojected(b, self.degrees())
        b.finished(True, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assertFalse(os.path.exists(self.out))

    def test_the_form_never_shows_the_work_crs(self):
        self.assertIn("work_epsg", form.CORE_FILLED)

    def test_adding_a_table_row_is_enough(self):
        entry = {
            "algorithm": "native:fake",
            "translate": lambda params, layer: {"INPUT": layer},
            "output": "OUTPUT",
            "input": "layer_id",
        }
        registry = gestures.GestureRegistry()
        analysis.register_all(registry, {"analysis.fake": entry}, backend_factory=lambda: self.backend())
        self.assertEqual(registry.ids(), ["analysis.fake"])
        gesture = registry.create("analysis.fake")
        queue = []
        gesture._schedule = queue.append
        gesture.start({"layer_id": "g", "out": self.out}, lambda result=None, error=None: None)
        queue.pop(0)()
        algo, p = gesture._backend.calls[0]
        self.assertEqual((algo, p["OUTPUT"]), ("native:fake", self.out))

    def test_default_table_registers_the_buffer(self):
        registry = gestures.GestureRegistry()
        analysis.register_all(registry, backend_factory=lambda: self.backend())
        self.assertIn("analysis.buffer", registry.ids())
        self.assertIn("analysis.intersect", registry.ids())
        self.assertIn("analysis.select_by_attribute", registry.ids())
        self.assertIn("analysis.count_points_in_polygon", registry.ids())


class IntersectTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "2-analysis.intersect.gpkg")
        self.entry = analysis.ALGORITHMS["analysis.intersect"]
        self.backend = FakeBackend([FakeLayer("a"), FakeLayer("b", name="tampon"), FakeLayer("r", vector=False)])

    def tearDown(self):
        self.dir.cleanup()

    def params(self, **extra):
        p = {"layer_id": "a", "overlay_layer_id": "b", "out": self.out}
        p.update(extra)
        return p

    def test_two_layers_go_to_the_algorithm(self):
        g, calls = start(self.entry, self.backend, self.params())
        algo, p = self.backend.calls[0]
        self.assertEqual(algo, "native:intersection")
        self.assertEqual((p["INPUT"].lid, p["OVERLAY"].lid), ("a", "b"))
        self.assertEqual(p["OUTPUT"], self.out)
        self.backend.finished(True, {})
        self.assertIsNone(calls[0][1])
        self.assertEqual(calls[0][0]["layer_id"], "out_1")

    def test_same_layer_refused(self):
        _, calls = start(self.entry, self.backend, self.params(overlay_layer_id="a"))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertEqual(self.backend.calls, [])

    def test_unknown_or_raster_overlay_refused(self):
        _, calls = start(self.entry, self.backend, self.params(overlay_layer_id="nope"))
        self.assertEqual(calls[0][1].code, "layer.not_found")
        _, calls = start(self.entry, self.backend, self.params(overlay_layer_id="r"))
        self.assertEqual(calls[0][1].code, "layer.not_vector")
        self.assertEqual(self.backend.calls, [])

    def test_degrees_are_accepted(self):
        backend = FakeBackend([FakeLayer("a", metric=False), FakeLayer("b", metric=False)])
        start(self.entry, backend, self.params())
        self.assertEqual(len(backend.calls), 1)  # l'intersection ne mesure rien


class DifferenceTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "6-analysis.difference.gpkg")
        self.entry = analysis.ALGORITHMS["analysis.difference"]
        self.backend = FakeBackend([FakeLayer("a"), FakeLayer("b", name="ebc"), FakeLayer("r", vector=False)])

    def tearDown(self):
        self.dir.cleanup()

    def params(self, **extra):
        p = {"layer_id": "a", "overlay_layer_id": "b", "out": self.out}
        p.update(extra)
        return p

    def test_two_layers_go_to_the_algorithm(self):
        g, calls = start(self.entry, self.backend, self.params())
        algo, p = self.backend.calls[0]
        self.assertEqual(algo, "native:difference")
        self.assertEqual((p["INPUT"].lid, p["OVERLAY"].lid), ("a", "b"))
        self.assertEqual(p["OUTPUT"], self.out)
        self.assertNotIn("GRID_SIZE", p)
        self.backend.finished(True, {})
        self.assertIsNone(calls[0][1])
        self.assertEqual(calls[0][0]["layer_id"], "out_1")

    def test_same_layer_refused(self):
        _, calls = start(self.entry, self.backend, self.params(overlay_layer_id="a"))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertEqual(self.backend.calls, [])

    def test_unknown_or_raster_overlay_refused(self):
        _, calls = start(self.entry, self.backend, self.params(overlay_layer_id="nope"))
        self.assertEqual(calls[0][1].code, "layer.not_found")
        _, calls = start(self.entry, self.backend, self.params(overlay_layer_id="r"))
        self.assertEqual(calls[0][1].code, "layer.not_vector")
        self.assertEqual(self.backend.calls, [])

    def test_the_command_is_cancellable(self):
        self.assertIn("native:difference", analysis.CANCELLABLE_ALGORITHMS)

    def test_degrees_are_accepted(self):
        backend = FakeBackend([FakeLayer("a", metric=False), FakeLayer("b", metric=False)])
        start(self.entry, backend, self.params())
        self.assertEqual(len(backend.calls), 1)


class SelectByAttributeTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "3-analysis.select_by_attribute.gpkg")
        self.entry = analysis.ALGORITHMS["analysis.select_by_attribute"]
        self.backend = FakeBackend([FakeLayer("a"), FakeLayer("w", crs="EPSG:4326", metric=False)])

    def tearDown(self):
        self.dir.cleanup()

    def params(self, **extra):
        p = {"layer_id": "a", "field": "zone", "operator": "eq", "value": "U", "out": self.out}
        p.update(extra)
        return p

    def test_equal_filter_passes_three_separate_parameters(self):
        start(self.entry, self.backend, self.params())
        algo, p = self.backend.calls[0]
        self.assertEqual(algo, "native:extractbyattribute")
        self.assertEqual((p["FIELD"], p["OPERATOR"], p["VALUE"]), ("zone", 0, "U"))
        self.assertNotIn("EXPRESSION", p)
        self.assertEqual(p["OUTPUT"], self.out)

    def test_every_operator_has_a_distinct_code(self):
        codes = []
        for op in ("eq", "ne", "lt", "lte", "gt", "gte", "contains", "begins_with"):
            backend = FakeBackend([FakeLayer("a")])
            start(self.entry, backend, self.params(operator=op))
            codes.append(backend.calls[0][1]["OPERATOR"])
        self.assertEqual(len(set(codes)), 8)

    def test_numeric_value_stays_text(self):
        start(self.entry, self.backend, self.params(field="pop", operator="gt", value="1000"))
        self.assertEqual(self.backend.calls[0][1]["VALUE"], "1000")

    def test_user_text_is_never_interpreted(self):
        evil = "U\" OR 1=1 --"
        start(self.entry, self.backend, self.params(value=evil))
        self.assertEqual(self.backend.calls[0][1]["VALUE"], evil)

    def test_no_feature_retained_gives_an_empty_layer(self):
        backend = FakeBackend([FakeLayer("a")], loaded_count=0)
        _, calls = start(self.entry, backend, self.params(value="zzz"))
        backend.finished(True, {})
        self.assertEqual(calls[0][0]["feature_count"], 0)

    def test_unknown_field_refused(self):
        _, calls = start(self.entry, self.backend, self.params(field="absent"))
        self.assertEqual(calls[0][1].code, "analysis.unknown_field")
        self.assertEqual(self.backend.calls, [])

    def test_bad_operator_refused_even_if_the_core_let_it_through(self):
        _, calls = start(self.entry, self.backend, self.params(operator="is_null"))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")

    def test_unknown_layer_and_cancellation(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="nope"))
        self.assertEqual(calls[0][1].code, "layer.not_found")
        g, calls = start(self.entry, self.backend, self.params())
        g.cancel()
        self.backend.finished(False, {})
        self.assertEqual(calls[0][1].code, "qgis.cancelled")
        self.assertFalse(os.path.exists(self.out))

    def test_any_crs_is_accepted(self):
        start(self.entry, self.backend, self.params(layer_id="w"))
        self.assertEqual(len(self.backend.calls), 1)


class CountPointsInPolygonTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "4-analysis.count_points_in_polygon.gpkg")
        self.entry = analysis.ALGORITHMS["analysis.count_points_in_polygon"]
        points = FakeLayer("p", name="gares", fields=("nom", "poids"))
        points.fields = [("nom", "String"), ("poids", "Real"), ("entier", "Integer64")]
        self.backend = FakeBackend(
            [
                FakeLayer("z", name="communes", geometry="Polygon", fields=("nom", "pop")),
                points,
                FakeLayer("r", vector=False),
            ],
            loaded_count=3,
        )

    def tearDown(self):
        self.dir.cleanup()

    def params(self, **extra):
        p = {"layer_id": "z", "points_layer_id": "p", "label_field": "nom", "out": self.out}
        p.update(extra)
        return p

    def test_count_with_a_zone_without_point(self):
        self.backend.pairs = [("Villeneuve", 5), ("Orly", 3), ("Vide", 0)]
        _, calls = start(self.entry, self.backend, self.params())
        algo, p = self.backend.calls[0]
        self.assertEqual(algo, "native:countpointsinpolygon")
        self.assertEqual((p["POLYGONS"].lid, p["POINTS"].lid), ("z", "p"))
        self.assertEqual(p["WEIGHT"], "")
        self.assertEqual(p["OUTPUT"], self.out)
        self.backend.finished(True, {})
        self.assertEqual(len(self.backend.calls), 1)  # sans pondération : une seule passe
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(result["feature_count"], 3)
        self.assertNotIn("zones", result)
        self.assertEqual(
            result["rows"],
            [
                {"label": "Villeneuve", "values": {"count": {"value": 5, "unit": "points"}}},
                {"label": "Orly", "values": {"count": {"value": 3, "unit": "points"}}},
                {"label": "Vide", "values": {"count": {"value": 0, "unit": "points"}}},
            ],
        )
        self.assertFalse(result["truncated"])
        self.assertEqual(self.backend.counts_call, (p["FIELD"], "nom", 100, None))

    def test_weighted_count_runs_two_passes_with_distinct_fields(self):
        self.backend.pairs = [("Nord", 5), ("Sud", 3)]
        self.backend.sums = {"Nord": 41.5, "Sud": 12.0}
        _, calls = start(self.entry, self.backend, self.params(weight_field="poids"))
        algo, first = self.backend.calls[0]
        self.assertEqual((algo, first["WEIGHT"], first["OUTPUT"]), ("native:countpointsinpolygon", "poids", "TEMPORARY_OUTPUT"))
        self.backend.finished(True, {"OUTPUT": "ponderee"})
        algo, second = self.backend.calls[1]
        self.assertEqual(algo, "native:countpointsinpolygon")
        self.assertEqual(second["POLYGONS"].lid, "ponderee")
        self.assertEqual(second["POINTS"].lid, "p")
        self.assertEqual((second["WEIGHT"], second["OUTPUT"]), ("", self.out))
        self.assertNotEqual(first["FIELD"], second["FIELD"])
        self.backend.finished(True, {})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(
            result["rows"][0],
            {
                "label": "Nord",
                "values": {
                    "count": {"value": 5, "unit": "points"},
                    "weighted_sum": {"value": 41.5, "unit": None},
                },
            },
        )
        self.assertEqual(self.backend.counts_call, (second["FIELD"], "nom", 100, first["FIELD"]))

    def test_non_numeric_weight_field_refused_before_any_write(self):
        _, calls = start(self.entry, self.backend, self.params(weight_field="nom"))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertEqual(self.backend.calls, [])
        self.assertFalse(os.path.exists(self.out))

    def test_unknown_weight_field_refused(self):
        _, calls = start(self.entry, self.backend, self.params(weight_field="absent"))
        self.assertEqual(calls[0][1].code, "analysis.unknown_field")
        self.assertEqual(self.backend.calls, [])

    def test_integer_weight_field_is_numeric(self):
        start(self.entry, self.backend, self.params(weight_field="entier"))
        self.assertEqual(len(self.backend.calls), 1)

    def test_label_field_is_optional(self):
        p = self.params()
        del p["label_field"]
        self.backend.pairs = [("1", 2)]
        _, calls = start(self.entry, self.backend, p)
        self.backend.finished(True, {})
        self.assertIsNone(calls[0][1])
        self.assertIsNone(self.backend.counts_call[1])

    def test_unknown_label_field_refused(self):
        _, calls = start(self.entry, self.backend, self.params(label_field="absent"))
        self.assertEqual(calls[0][1].code, "analysis.unknown_field")
        self.assertEqual(self.backend.calls, [])

    def test_more_than_100_zones_are_truncated(self):
        self.backend.pairs = [(str(i), i) for i in range(150)]
        self.backend.loaded_count = 150
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {})
        result = calls[0][0]
        self.assertEqual(len(result["rows"]), 100)
        self.assertTrue(result["truncated"])
        self.assertEqual(result["feature_count"], 150)

    def test_no_zone_gives_empty_rows(self):
        self.backend.pairs = []
        self.backend.loaded_count = 0
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {})
        result = calls[0][0]
        self.assertEqual((result["rows"], result["truncated"]), ([], False))

    def test_old_id_is_gone_from_the_table(self):
        self.assertNotIn("analysis.zonal_statistics", analysis.ALGORITHMS)

    def test_same_layer_refused(self):
        _, calls = start(self.entry, self.backend, self.params(points_layer_id="z"))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertEqual(self.backend.calls, [])

    def test_unknown_or_raster_layers_refused(self):
        for key, value, code in (
            ("layer_id", "nope", "layer.not_found"),
            ("layer_id", "r", "layer.not_vector"),
            ("points_layer_id", "nope", "layer.not_found"),
            ("points_layer_id", "r", "layer.not_vector"),
        ):
            _, calls = start(self.entry, self.backend, self.params(**{key: value}))
            self.assertEqual(calls[0][1].code, code)
        self.assertEqual(self.backend.calls, [])

    def test_zones_must_be_polygons(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="p", points_layer_id="z"))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertEqual(self.backend.calls, [])

    def test_cancellation_leaves_no_file(self):
        g, calls = start(self.entry, self.backend, self.params())
        g.cancel()
        self.backend.finished(False, {})
        self.assertEqual(calls[0][1].code, "qgis.cancelled")
        self.assertFalse(os.path.exists(self.out))


TAIL = ("n", "distance", "feature_x", "feature_y", "nearest_x", "nearest_y")


class DissolveTest(unittest.TestCase):
    """Fusion par champ : `native:dissolve`, une entité par groupe, champs vérifiés un à un."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "4-analysis.dissolve.gpkg")
        self.entry = analysis.ALGORITHMS["analysis.dissolve"]
        self.backend = FakeBackend(
            [
                FakeLayer("c", name="parcelles", geometry="Polygon", fields=("commune", "zone", "nom")),
                FakeLayer("r", vector=False),
            ],
            loaded_count=2,
        )

    def tearDown(self):
        self.dir.cleanup()

    def params(self, **extra):
        p = {"layer_id": "c", "fields": ["commune"], "out": self.out}
        p.update(extra)
        return p

    def test_the_layer_is_dissolved_on_the_named_fields(self):
        _, calls = start(self.entry, self.backend, self.params(fields=["commune", "zone"]))
        algo, p = self.backend.calls[0]
        self.assertEqual(algo, "native:dissolve")
        self.assertEqual(p["INPUT"].lid, "c")
        self.assertEqual(p["FIELD"], ["commune", "zone"])
        self.assertIs(p["SEPARATE_DISJOINT"], False)
        self.assertEqual(p["OUTPUT"], self.out)
        self.assertEqual(len(self.backend.calls), 1)
        self.backend.finished(True, {"OUTPUT": self.out})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(
            result,
            {"layer_id": "out_1", "name": "4-analysis.dissolve", "feature_count": 2, "crs": "EPSG:2154"},
        )

    def test_every_field_is_checked_before_any_launch(self):
        for fields in (["absent"], ["commune", "absent"], ["absent", "commune"]):
            _, calls = start(self.entry, self.backend, self.params(fields=fields))
            self.assertEqual(calls[0][1].code, "analysis.unknown_field", fields)
            self.assertEqual(self.backend.calls, [])

    def test_a_missing_or_empty_field_list_is_refused_before_any_launch(self):
        for bad in ("absent", "commune", [], None, {"commune": 1}):
            params = self.params()
            if bad == "absent":
                del params["fields"]
            else:
                params["fields"] = bad
            _, calls = start(self.entry, self.backend, params)
            self.assertEqual(calls[0][1].code, "analysis.bad_params", bad)
            self.assertEqual(self.backend.calls, [])

    def test_the_input_must_be_a_known_vector_layer(self):
        for extra, code in (({"layer_id": "r"}, "layer.not_vector"), ({"layer_id": "absente"}, "layer.not_found")):
            _, calls = start(self.entry, self.backend, self.params(**extra))
            self.assertEqual(calls[0][1].code, code, extra)
        self.assertEqual(self.backend.calls, [])

    def test_the_row_has_one_step_and_is_cancellable(self):
        self.assertEqual([s["algorithm"] for s in analysis.chain_of(self.entry)], ["native:dissolve"])
        self.assertEqual(self.entry["chain_version"], 1)
        self.assertIn("native:dissolve", analysis.CANCELLABLE_ALGORITHMS)


class JoinTableTest(unittest.TestCase):
    """Jointure d'un tableau : `native:joinattributestable`, première correspondance, aucune entité
    écartée ; le compte des entités sans ligne vient de la sortie de l'algorithme."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "4-analysis.join_table.gpkg")
        self.entry = analysis.ALGORITHMS["analysis.join_table"]
        self.backend = FakeBackend(
            [
                FakeLayer("c", name="communes", geometry="Polygon", fields=("code", "nom")),
                FakeLayer("t", name="prix", geometry="NoGeometry", fields=("CODGEO", "prix")),
                FakeLayer("r", vector=False),
            ],
            loaded_count=5,
        )

    def tearDown(self):
        self.dir.cleanup()

    def params(self, **extra):
        p = {"layer_id": "c", "table_layer_id": "t", "field": "code", "table_field": "CODGEO", "out": self.out}
        p.update(extra)
        return p

    def test_the_table_is_joined_on_the_two_named_fields(self):
        _, calls = start(self.entry, self.backend, self.params())
        algo, p = self.backend.calls[0]
        self.assertEqual(algo, "native:joinattributestable")
        self.assertEqual((p["INPUT"].lid, p["INPUT_2"].lid), ("c", "t"))
        self.assertEqual((p["FIELD"], p["FIELD_2"]), ("code", "CODGEO"))
        self.assertEqual(p["FIELDS_TO_COPY"], [])
        self.assertEqual(p["METHOD"], 1)  # première correspondance : une ligne par entité
        self.assertFalse(p["DISCARD_NONMATCHING"])
        self.assertEqual(p["PREFIX"], "")
        self.assertEqual(p["OUTPUT"], self.out)
        self.assertEqual(len(self.backend.calls), 1)
        self.backend.finished(True, {"OUTPUT": self.out, "UNJOINABLE_COUNT": 1})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(
            result,
            {"layer_id": "out_1", "name": "4-analysis.join_table", "feature_count": 5, "crs": "EPSG:2154",
             "unmatched_count": 1},
        )

    def test_no_unmatched_feature(self):
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {"OUTPUT": self.out, "UNJOINABLE_COUNT": 0})
        self.assertEqual(calls[0][0]["unmatched_count"], 0)

    def test_a_missing_count_fails_cleanly(self):
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {"OUTPUT": self.out})
        self.assertEqual(calls[0][1].code, "analysis.failed")

    def test_an_unknown_field_is_refused_on_either_side(self):
        for extra in ({"field": "absent"}, {"table_field": "absent"}):
            _, calls = start(self.entry, self.backend, self.params(**extra))
            self.assertEqual(calls[0][1].code, "analysis.unknown_field", extra)
            self.assertEqual(self.backend.calls, [])

    def test_the_table_must_be_a_known_vector_layer_and_not_the_input(self):
        for extra, code in (
            ({"table_layer_id": "r"}, "layer.not_vector"),
            ({"table_layer_id": "absente"}, "layer.not_found"),
            ({"table_layer_id": "c"}, "analysis.bad_params"),
        ):
            _, calls = start(self.entry, self.backend, self.params(**extra))
            self.assertEqual(calls[0][1].code, code, extra)
        self.assertEqual(self.backend.calls, [])

    def test_the_row_has_one_step_and_is_cancellable(self):
        self.assertEqual([s["algorithm"] for s in analysis.chain_of(self.entry)], ["native:joinattributestable"])
        self.assertEqual(self.entry["chain_version"], 1)
        self.assertIn("native:joinattributestable", analysis.CANCELLABLE_ALGORITHMS)


class NearestTest(unittest.TestCase):
    """Plus proche voisin : `native:joinbynearest` puis une seule ligne par entité ; limite en
    mètres, aucune entité écartée ; une couche en degrés est reprojetée d'abord vers `work_epsg`
    (comme le tampon). Le champ de distance est lu sur la couche, jamais supposé."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "3-analysis.nearest.gpkg")
        self.entry = analysis.ALGORITHMS["analysis.nearest"]
        self.backend = FakeBackend(
            [
                FakeLayer("p", name="parcelles", geometry="Polygon"),
                FakeLayer("g", name="gares"),
                FakeLayer("w", name="gares_wgs", crs="EPSG:4326", metric=False),
                FakeLayer("r", vector=False),
            ],
            loaded_count=5,
        )
        self.backend.out_fields = ("nom",) + TAIL

    def tearDown(self):
        self.dir.cleanup()

    def params(self, **extra):
        p = {"layer_id": "p", "target_layer_id": "g", "out": self.out}
        p.update(extra)
        return p

    def run_chain(self, **extra):
        _, calls = start(self.entry, self.backend, self.params(**extra))
        self.backend.finished(True, {"OUTPUT": "jointe"})  # la jointure, puis la garde du rang 1
        if len(self.backend.calls) > 1:
            self.backend.finished(True, {})
        return calls

    def test_a_metric_layer_joins_its_nearest_neighbour(self):
        _, calls = start(self.entry, self.backend, self.params())
        algo, p = self.backend.calls[0]
        self.assertEqual(algo, "native:joinbynearest")
        self.assertEqual((p["INPUT"].lid, p["INPUT_2"].lid), ("p", "g"))
        self.assertEqual(p["NEIGHBORS"], 1)
        self.assertFalse(p["DISCARD_NONMATCHING"])
        self.assertIsNone(p["MAX_DISTANCE"])
        self.assertEqual(p["OUTPUT"], "TEMPORARY_OUTPUT")
        self.backend.finished(True, {"OUTPUT": "jointe"})
        algo, p = self.backend.calls[1]
        self.assertEqual(algo, "native:extractbyexpression")
        self.assertEqual(p["INPUT"].lid, "jointe")
        self.assertEqual(p["OUTPUT"], self.out)
        self.backend.finished(True, {})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(
            result,
            {"layer_id": "out_1", "name": "3-analysis.nearest", "feature_count": 5, "crs": "EPSG:2154",
             "distance_field": "distance", "unit": "m", "unmatched_count": 0},
        )
        self.assertEqual(self.backend.null_call, ("out_1", "distance"))

    def test_ties_keep_one_row_per_feature(self):
        # À égale distance, QGIS rend une ligne par voisin, de rang 1, 2, 3 : seul le rang 1 reste.
        self.run_chain()
        self.assertEqual(self.backend.calls[1][1]["EXPRESSION"], '"n" = 1 OR "n" IS NULL')

    def test_the_distance_field_is_read_from_the_layer_when_qgis_renames_it(self):
        self.backend.out_fields = ("distance", "n", "n_2", "distance_2", "feature_x", "feature_y", "nearest_x", "nearest_y")
        calls = self.run_chain()
        self.assertEqual(self.backend.calls[1][1]["EXPRESSION"], '"n_2" = 1 OR "n_2" IS NULL')
        self.assertEqual(calls[0][0]["distance_field"], "distance_2")
        self.assertEqual(self.backend.null_call, ("out_1", "distance_2"))

    def test_unexpected_fields_fail_cleanly(self):
        self.backend.out_fields = ("a", "b")
        calls = self.run_chain()
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assertFalse(os.path.exists(self.out))

    def test_an_empty_input_is_not_an_error(self):
        self.backend.temporary_count = 0
        self.backend.loaded_count = 0
        calls = self.run_chain()
        self.assertIsNone(calls[0][1])
        self.assertEqual(calls[0][0]["feature_count"], 0)

    def test_a_layer_in_degrees_is_reprojected_first_and_measured_in_meters(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="w", target_layer_id="g", work_epsg=2154))
        self.assertEqual(self.backend.calls[0][0], "native:reprojectlayer")
        self.assertEqual(self.backend.calls[0][1]["TARGET_CRS"], "EPSG:2154")
        self.backend.finished(True, {"OUTPUT": "reprojetee"})
        algo, p = self.backend.calls[1]
        self.assertEqual(algo, "native:joinbynearest")
        self.assertEqual(p["INPUT"].lid, "reprojetee")
        self.assertEqual(p["INPUT_2"].lid, "g")  # la cible n'est pas reprojetée par le geste
        self.backend.finished(True, {"OUTPUT": "jointe"})
        self.assertEqual(self.backend.calls[2][0], "native:extractbyexpression")
        self.backend.finished(True, {})
        self.assertIsNone(calls[0][1])

    def test_without_work_crs_a_layer_in_degrees_is_refused(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="w"))
        self.assertEqual(calls[0][1].code, "analysis.crs_not_metric")
        self.assertEqual(self.backend.calls, [])

    def test_max_distance_is_given_in_meters(self):
        for limit, meters in (({"value": 500, "unit": "m"}, 500.0), ({"value": 0.5, "unit": "km"}, 500.0)):
            self.backend.calls.clear()
            start(self.entry, self.backend, self.params(max_distance=limit))
            self.assertEqual(self.backend.calls[0][1]["MAX_DISTANCE"], meters)

    def test_unmatched_features_are_kept_and_counted(self):
        self.backend.nulls = 2
        calls = self.run_chain(max_distance={"value": 500, "unit": "m"})
        self.assertEqual(calls[0][0]["unmatched_count"], 2)
        self.assertEqual(calls[0][0]["feature_count"], 5)

    def test_an_empty_target_leaves_every_feature_without_neighbour(self):
        self.backend.items["g"].count = 0
        self.backend.loaded_count, self.backend.nulls = 5, 5
        calls = self.run_chain()
        self.assertEqual(self.backend.calls[0][0], "native:joinbynearest")
        result = calls[0][0]
        self.assertEqual(result["unmatched_count"], result["feature_count"])

    def test_same_layer_refused(self):
        _, calls = start(self.entry, self.backend, self.params(target_layer_id="p"))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertEqual(self.backend.calls, [])

    def test_unknown_or_raster_layers_refused(self):
        for key, value, code in (
            ("layer_id", "nope", "layer.not_found"),
            ("layer_id", "r", "layer.not_vector"),
            ("target_layer_id", "nope", "layer.not_found"),
            ("target_layer_id", "r", "layer.not_vector"),
        ):
            _, calls = start(self.entry, self.backend, self.params(**{key: value}))
            self.assertEqual(calls[0][1].code, code)
        self.assertEqual(self.backend.calls, [])

    def test_cancellation_leaves_no_file(self):
        g, calls = start(self.entry, self.backend, self.params())
        g.cancel()
        self.backend.finished(False, {})
        self.assertEqual(calls[0][1].code, "qgis.cancelled")
        self.assertFalse(os.path.exists(self.out))


class DistanceMatrixTest(unittest.TestCase):
    """Matrice de distances : `qgis:distancematrix`, type linéaire, une ligne par paire ; couche de
    départ en degrés reprojetée d'abord vers `work_epsg` ; refus avant tout lancement ; lignes lues du
    tableau écrit, jamais ajouté au projet."""

    HEADER = ["InputID", "TargetID", "Distance"]

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "3-analysis.distance_matrix.csv")
        self.entry = analysis.ALGORITHMS["analysis.distance_matrix"]
        self.backend = FakeBackend(
            [
                FakeLayer("e", name="ecoles", count=4, fields=("nom",)),
                FakeLayer("g", name="gares", count=3, fields=("nom",)),
                FakeLayer("w", name="ecoles_wgs", crs="EPSG:4326", metric=False, count=4, fields=("nom",)),
                FakeLayer("p", name="parcelles", geometry="Polygon", fields=("nom",)),
                FakeLayer("l", name="routes", geometry="Line", fields=("nom",)),
                FakeLayer("m", name="multipoints", multi=True, fields=("nom",)),
                FakeLayer("big", name="grande", count=400, fields=("nom",)),
                FakeLayer("r", vector=False),
            ]
        )
        self.backend.table = (self.HEADER, [["A", "G1", "120.5"], ["A", "G2", "80"], ["B", "G1", "15"]], 3)

    def tearDown(self):
        self.dir.cleanup()

    def params(self, **extra):
        p = {"layer_id": "e", "label_field": "nom", "target_layer_id": "g", "target_label_field": "nom", "out": self.out}
        p.update(extra)
        return p

    def run_chain(self, **extra):
        """La matrice, puis le tri des voisins : la dernière étape seule répond."""
        _, calls = start(self.entry, self.backend, self.params(**extra))
        self.backend.finished(True, {"OUTPUT": "matrice"})
        self.backend.finished(True, {})
        return calls

    def test_all_pairs_go_to_a_linear_matrix_written_as_the_table(self):
        _, calls = start(self.entry, self.backend, self.params())
        algo, p = self.backend.calls[0]
        self.assertEqual(algo, "qgis:distancematrix")
        self.assertEqual((p["INPUT"].lid, p["TARGET"].lid), ("e", "g"))
        self.assertEqual((p["INPUT_FIELD"], p["TARGET_FIELD"]), ("nom", "nom"))
        self.assertEqual(p["MATRIX_TYPE"], 0)  # linéaire, jamais « standard » ni « résumé »
        self.assertEqual(p["NEAREST_POINTS"], 0)  # 0 : toutes les cibles
        self.assertEqual(p["OUTPUT"], "TEMPORARY_OUTPUT")
        self.backend.finished(True, {"OUTPUT": "matrice"})
        algo, p = self.backend.calls[1]
        self.assertEqual(algo, "native:extractbyexpression")
        self.assertEqual((p["INPUT"].lid, p["EXPRESSION"], p["OUTPUT"]), ("matrice", "true", self.out))
        self.backend.finished(True, {})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(
            result,
            {
                "file": self.out,
                "pair_count": 3,
                "rows": [
                    {"label": "A → G2", "values": {"distance": {"value": 80.0, "unit": "m"}}},
                    {"label": "A → G1", "values": {"distance": {"value": 120.5, "unit": "m"}}},
                    {"label": "B → G1", "values": {"distance": {"value": 15.0, "unit": "m"}}},
                ],
                "truncated": False,
            },
        )
        self.assertEqual(self.backend.table_call, (self.out, 100))
        self.assertFalse(hasattr(self.backend, "loaded"))  # le tableau n'est jamais ajouté au projet

    def test_neighbors_limit_the_targets_of_each_start(self):
        self.run_chain(neighbors=2)
        self.assertEqual(self.backend.calls[0][1]["NEAREST_POINTS"], 2)
        # À égale distance, QGIS garde toutes les cibles : la seconde étape ne garde que les k premières.
        self.assertEqual(
            self.backend.calls[1][1]["EXPRESSION"],
            'array_find(array_agg($id, group_by:="InputID", order_by:="Distance"), $id) < 2',
        )

    def test_repeated_or_empty_labels_are_refused_only_with_neighbors(self):
        self.backend.repeated = True
        _, calls = start(self.entry, self.backend, self.params(neighbors=2))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertIn("unique", calls[0][1].message)
        self.assertEqual(self.backend.calls, [])
        self.assertEqual(self.backend.repeated_call, ("e", "nom"))
        # Sans nombre de voisins, rien n'est regroupé : la matrice est faite.
        start(self.entry, self.backend, self.params())
        self.assertEqual(self.backend.calls[0][0], "qgis:distancematrix")

    def test_a_bad_neighbors_value_is_refused_before_any_launch(self):
        for bad in (0, -1, 1.5, "2", True):
            _, calls = start(self.entry, self.backend, self.params(neighbors=bad))
            self.assertEqual(calls[0][1].code, "analysis.bad_params", bad)
        self.assertEqual(self.backend.calls, [])

    def test_a_layer_in_degrees_is_reprojected_first_and_measured_in_meters(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="w", work_epsg=2154))
        self.assertEqual(self.backend.calls[0][0], "native:reprojectlayer")
        self.assertEqual(self.backend.calls[0][1]["TARGET_CRS"], "EPSG:2154")
        self.backend.finished(True, {"OUTPUT": "reprojetee"})
        algo, p = self.backend.calls[1]
        self.assertEqual(algo, "qgis:distancematrix")
        self.assertEqual(p["INPUT"].lid, "reprojetee")
        self.assertEqual(p["TARGET"].lid, "g")  # la cible n'est pas reprojetée par le geste
        self.backend.finished(True, {"OUTPUT": "matrice"})
        self.assertEqual(self.backend.calls[2][0], "native:extractbyexpression")
        self.backend.finished(True, {})
        self.assertIsNone(calls[0][1])

    def test_without_work_crs_a_layer_in_degrees_is_refused(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="w"))
        self.assertEqual(calls[0][1].code, "analysis.crs_not_metric")
        self.assertEqual(self.backend.calls, [])

    def test_a_truncated_table_reports_the_full_pair_count(self):
        self.backend.table = (self.HEADER, [["A", "G%d" % i, str(i)] for i in range(150)], 150)
        calls = self.run_chain()
        result = calls[0][0]
        self.assertEqual((len(result["rows"]), result["pair_count"], result["truncated"]), (100, 150, True))

    def test_rows_of_one_start_are_listed_nearest_first(self):
        self.backend.table = (self.HEADER, [["A", "G1", "30"], ["B", "G1", "5"], ["A", "G2", "10"], ["B", "G2", "2"]], 4)
        calls = self.run_chain()
        self.assertEqual(
            [row["label"] for row in calls[0][0]["rows"]],
            ["A → G2", "A → G1", "B → G2", "B → G1"],
        )

    def test_an_empty_name_falls_back_to_the_rank(self):
        self.backend.table = (self.HEADER, [["", "G1", "30"], ["A", None, "5"]], 2)
        calls = self.run_chain()
        self.assertEqual([row["label"] for row in calls[0][0]["rows"]], ["1", "2"])

    def test_unexpected_columns_fail_cleanly(self):
        self.backend.table = (["a", "b"], [["x", "y"]], 1)
        calls = self.run_chain()
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assertFalse(os.path.exists(self.out))

    def test_too_many_pairs_without_neighbors_are_refused_before_any_launch(self):
        # 400 x 400 = 160 000 paires : au-delà de 100 000.
        self.backend.items["big2"] = FakeLayer("big2", name="grande2", count=400, fields=("nom",))
        _, calls = start(self.entry, self.backend, self.params(layer_id="big", target_layer_id="big2"))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertIn("voisins", calls[0][1].message)
        self.assertEqual(self.backend.calls, [])
        self.assertFalse(os.path.exists(self.out))

    def test_neighbors_lift_the_pair_ceiling(self):
        self.backend.items["big2"] = FakeLayer("big2", name="grande2", count=400, fields=("nom",))
        self.run_chain(layer_id="big", target_layer_id="big2", neighbors=3)
        self.assertEqual(self.backend.calls[0][1]["NEAREST_POINTS"], 3)

    def test_exactly_the_ceiling_is_accepted(self):
        self.backend.items["a"] = FakeLayer("a", name="a", count=1000, fields=("nom",))
        self.backend.items["b"] = FakeLayer("b", name="b", count=100, fields=("nom",))
        start(self.entry, self.backend, self.params(layer_id="a", target_layer_id="b"))
        self.assertEqual(self.backend.calls[0][0], "qgis:distancematrix")

    def test_lines_polygons_and_multipoints_are_refused_before_any_launch(self):
        for key, value, code in (
            ("layer_id", "p", "analysis.bad_params"),
            ("layer_id", "l", "analysis.bad_params"),
            ("target_layer_id", "p", "analysis.bad_params"),
            ("target_layer_id", "l", "analysis.bad_params"),
            ("layer_id", "m", "analysis.bad_params"),
            ("target_layer_id", "m", "analysis.bad_params"),
        ):
            _, calls = start(self.entry, self.backend, self.params(**{key: value}))
            self.assertEqual(calls[0][1].code, code, (key, value))
        self.assertEqual(self.backend.calls, [])

    def test_the_multipoint_refusal_names_the_layer(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="m"))
        self.assertIn("multipoints", calls[0][1].message)

    def test_an_unknown_label_field_is_refused(self):
        for key in ("label_field", "target_label_field"):
            _, calls = start(self.entry, self.backend, self.params(**{key: "absent"}))
            self.assertEqual(calls[0][1].code, "analysis.unknown_field")
        self.assertEqual(self.backend.calls, [])

    def test_same_layer_refused(self):
        _, calls = start(self.entry, self.backend, self.params(target_layer_id="e"))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertEqual(self.backend.calls, [])

    def test_unknown_or_raster_layers_refused(self):
        for key, value, code in (
            ("layer_id", "nope", "layer.not_found"),
            ("layer_id", "r", "layer.not_vector"),
            ("target_layer_id", "nope", "layer.not_found"),
            ("target_layer_id", "r", "layer.not_vector"),
        ):
            _, calls = start(self.entry, self.backend, self.params(**{key: value}))
            self.assertEqual(calls[0][1].code, code)
        self.assertEqual(self.backend.calls, [])

    def test_the_chain_is_registered_and_cancellable(self):
        self.assertEqual(self.entry["chain_version"], 1)
        self.assertEqual(analysis.validate_table(), [])
        self.assertTrue(analysis.derived_cancellable(analysis.ALGORITHMS)["analysis.distance_matrix"])

    def test_a_missing_algorithm_makes_the_command_unavailable(self):
        self.assertIn("analysis.distance_matrix", analysis.available_chains(analysis.ALGORITHMS, self.backend))
        for missing in ("qgis:distancematrix", "native:extractbyexpression"):
            self.backend.missing_algorithms = {missing}
            available = analysis.available_chains(analysis.ALGORITHMS, self.backend)
            self.assertNotIn("analysis.distance_matrix", available, missing)
            self.assertIn("analysis.buffer", available)

    def test_cancellation_leaves_no_file(self):
        g, calls = start(self.entry, self.backend, self.params())
        g.cancel()
        self.backend.finished(False, {})
        self.assertEqual(calls[0][1].code, "qgis.cancelled")
        self.assertFalse(os.path.exists(self.out))


def resolved_network(mode, **extra):
    """Contrat de réseau tel que le noyau le résout (`NetworkOptions::resolve`) : défauts du mode, 100 m."""
    network = {
        "speed": {"value": {"walk": 5.0, "car": 50.0}.get(mode, 5.0), "unit": "km/h"},
        "tolerance": {"value": 100.0, "unit": "m"},
    }
    network.update(extra)
    return network


class IsochroneTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "5-analysis.isochrone.gpkg")
        self.entry = analysis.ALGORITHMS["analysis.isochrone"]
        self.backend = FakeBackend(
            [
                FakeLayer("n", name="rues", geometry="Line"),
                FakeLayer("w", name="rues4326", crs="EPSG:4326", metric=False, geometry="Line"),
                FakeLayer("p", name="gares"),
                FakeLayer("g", name="communes", geometry="Polygon"),
                FakeLayer("r", vector=False),
            ],
            loaded_count=1,
        )

    def tearDown(self):
        self.dir.cleanup()

    def params(self, **extra):
        p = {
            "layer_id": "n",
            "origin": {"x": 652500, "y": 6850500, "epsg": 2154},
            "mode": "walk",
            "duration": {"value": 3, "unit": "min"},
            "out": self.out,
        }
        p.update(extra)
        # Le noyau écrit le contrat de réseau résolu (AD-28) : l'extension n'a aucune valeur par défaut.
        p.setdefault("network", resolved_network(p["mode"]))
        return p

    def test_service_area_then_convex_hull_write_one_file(self):
        _, calls = start(self.entry, self.backend, self.params())
        algo, p = self.backend.calls[0]
        self.assertEqual(algo, "native:serviceareafrompoint")
        self.assertEqual(p["STRATEGY"], 1)  # plus rapide
        self.assertEqual(p["DEFAULT_SPEED"], 5.0)
        self.assertAlmostEqual(p["TRAVEL_COST2"], 180 / 3600.0)  # en heures
        self.assertEqual(p["START_POINT"], "652500.0,6850500.0 [EPSG:2154]")
        self.assertEqual(p["OUTPUT_LINES"], "TEMPORARY_OUTPUT")  # jamais de fichier annexe
        self.assertFalse(os.path.exists(self.out))
        self.assertEqual(self.backend.near_call, ("n", 652500.0, 6850500.0, 2154, 100.0))
        self.backend.finished(True, {"OUTPUT_LINES": "tmp_1"})
        self.assertEqual(calls, [])  # la seconde étape tourne encore
        algo, p = self.backend.calls[1]
        self.assertEqual(algo, "native:convexhull")
        self.assertEqual(p["INPUT"].lid, "tmp_1")
        self.assertEqual(p["OUTPUT"], self.out)  # la seule sortie écrite
        self.backend.finished(True, {"OUTPUT": self.out})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(
            result, {"layer_id": "out_1", "name": "5-analysis.isochrone", "feature_count": 1, "crs": "EPSG:2154"}
        )
        self.assertTrue(os.path.exists(self.out))

    def test_car_is_faster_than_walking_and_seconds_equal_minutes(self):
        walk = FakeBackend([FakeLayer("n", geometry="Line")])
        start(self.entry, walk, self.params())
        car = FakeBackend([FakeLayer("n", geometry="Line")])
        start(self.entry, car, self.params(mode="car"))
        self.assertEqual(car.calls[0][1]["DEFAULT_SPEED"], 50.0)
        self.assertGreater(car.calls[0][1]["DEFAULT_SPEED"], walk.calls[0][1]["DEFAULT_SPEED"])
        secs = FakeBackend([FakeLayer("n", geometry="Line")])
        start(self.entry, secs, self.params(duration={"value": 180, "unit": "s"}))
        self.assertEqual(secs.calls[0][1]["TRAVEL_COST2"], walk.calls[0][1]["TRAVEL_COST2"])

    def test_network_contract_changes_the_calls(self):
        # Vitesse donnée : c'est elle, pas celle du mode.
        _, _ = start(self.entry, self.backend, self.params(network=resolved_network("walk", speed={"value": 20.0, "unit": "km/h"})))
        self.assertEqual(self.backend.calls[0][1]["DEFAULT_SPEED"], 20.0)
        # Champ de vitesse : posé, le champ numérique de la couche.
        backend = FakeBackend([FakeLayer("n", geometry="Line")])
        backend.layer("n").fields = [("vit", "Real"), ("sens", "String")]
        start(self.entry, backend, self.params(network=resolved_network("walk", speed_field="vit")))
        self.assertEqual(backend.calls[0][1]["SPEED_FIELD"], "vit")
        # Sens : champ et valeurs transmis.
        direction = {"field": "sens", "forward": "FT", "backward": "TF"}
        backend = FakeBackend([FakeLayer("n", geometry="Line")])
        backend.layer("n").fields = [("vit", "Real"), ("sens", "String")]
        start(self.entry, backend, self.params(network=resolved_network("walk", direction=direction)))
        p = backend.calls[0][1]
        self.assertEqual((p["DIRECTION_FIELD"], p["VALUE_FORWARD"], p["VALUE_BACKWARD"]), ("sens", "FT", "TF"))

    def test_tolerance_sets_the_origin_snap_distance(self):
        start(self.entry, self.backend, self.params(network=resolved_network("walk", tolerance={"value": 250.0, "unit": "m"})))
        self.assertEqual(self.backend.near_call[4], 250.0)
        backend = FakeBackend([FakeLayer("n", geometry="Line")])
        start(self.entry, backend, self.params(network=resolved_network("walk", tolerance={"value": 1.5, "unit": "km"})))
        self.assertEqual(backend.near_call[4], 1500.0)

    def test_unknown_speed_or_direction_field_refused_before_launch(self):
        for network in (
            resolved_network("walk", speed_field="absent"),
            resolved_network("walk", direction={"field": "absent", "forward": "a", "backward": "b"}),
        ):
            backend = FakeBackend([FakeLayer("n", geometry="Line")])
            _, calls = start(self.entry, backend, self.params(network=network))
            self.assertEqual(calls[0][1].code, "analysis.unknown_field")
            self.assertEqual(backend.calls, [])

    def test_missing_network_contract_refused_the_extension_has_no_default(self):
        params = self.params()
        del params["network"]
        _, calls = start(self.entry, self.backend, params)
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertEqual(self.backend.calls, [])

    def test_no_default_speed_or_snap_constant_in_the_table(self):
        for name in ("_SPEEDS_KMH", "_ORIGIN_SNAP_METERS"):
            self.assertFalse(hasattr(analysis, name), name)

    def test_no_speed_or_direction_field(self):
        start(self.entry, self.backend, self.params())
        p = self.backend.calls[0][1]
        self.assertEqual((p["SPEED_FIELD"], p["DIRECTION_FIELD"], p["DEFAULT_DIRECTION"]), ("", "", 2))

    def test_unknown_layer(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="nope"))
        self.assertEqual(calls[0][1].code, "layer.not_found")
        self.assertEqual(self.backend.calls, [])

    def test_non_line_layers_say_to_choose_lines(self):
        for lid in ("g", "p"):
            _, calls = start(self.entry, self.backend, self.params(layer_id=lid))
            self.assertEqual(calls[0][1].code, "analysis.bad_params")
            self.assertIn("couche de lignes", calls[0][1].message)
        self.assertEqual(self.backend.calls, [])

    def test_degrees_crs_refused(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="w"))
        self.assertEqual(calls[0][1].code, "analysis.crs_not_metric")
        self.assertEqual(self.backend.calls, [])

    def test_a_metric_network_is_unchanged_no_reprojection_no_transform(self):
        start(self.entry, self.backend, self.params())
        self.assertEqual(self.backend.calls[0][0], "native:serviceareafrompoint")
        self.assertIsNone(self.backend.transform_call)
        self.assertIsNone(self.backend.near_work)

    def test_a_network_in_degrees_is_reprojected_first_and_the_origin_follows(self):
        params = self.params(layer_id="w", work_epsg=2154, origin={"x": 6.1, "y": 45.9, "epsg": 4326})
        _, calls = start(self.entry, self.backend, params)
        algo, p = self.backend.calls[0]
        self.assertEqual((algo, p["TARGET_CRS"], p["OUTPUT"]), ("native:reprojectlayer", "EPSG:2154", "TEMPORARY_OUTPUT"))
        # Accrochage vérifié en mètres, dans le système de calcul.
        self.assertEqual(self.backend.near_work, 2154)
        self.assertEqual(self.backend.near_call, ("w", 6.1, 45.9, 4326, 100.0))
        self.backend.finished(True, {"OUTPUT": "reprojete"})
        algo, p = self.backend.calls[1]
        self.assertEqual(algo, "native:serviceareafrompoint")
        self.assertEqual(p["INPUT"].lid, "reprojete")
        self.assertEqual(self.backend.transform_call, (6.1, 45.9, 4326, 2154))
        self.assertEqual(p["START_POINT"], "1006.1,2045.9 [EPSG:2154]")
        self.backend.finished(True, {"OUTPUT_LINES": "tmp_1"})
        algo, p = self.backend.calls[2]
        self.assertEqual((algo, p["OUTPUT"]), ("native:convexhull", self.out))
        self.backend.finished(True, {"OUTPUT": self.out})
        self.assertIsNone(calls[0][1])

    def test_an_origin_already_in_the_work_system_is_not_transformed(self):
        start(self.entry, self.backend, self.params(layer_id="w", work_epsg=2154))
        self.backend.finished(True, {"OUTPUT": "reprojete"})
        self.assertIsNone(self.backend.transform_call)
        self.assertEqual(self.backend.calls[1][1]["START_POINT"], "652500.0,6850500.0 [EPSG:2154]")

    def test_a_network_in_degrees_with_an_origin_off_the_network_is_refused_before_launch(self):
        self.backend.near = False
        _, calls = start(self.entry, self.backend, self.params(layer_id="w", work_epsg=2154))
        self.assertEqual(calls[0][1].code, "analysis.origin_off_network")
        self.assertEqual(self.backend.calls, [])

    def test_a_work_system_not_in_meters_is_refused_before_launch(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="w", work_epsg=4326))
        self.assertEqual(calls[0][1].code, "analysis.crs_not_metric")
        self.assertEqual(self.backend.calls, [])

    def test_origin_far_from_the_network_refused_before_launch(self):
        self.backend.near = False
        _, calls = start(self.entry, self.backend, self.params())
        self.assertEqual(calls[0][1].code, "analysis.origin_off_network")
        self.assertEqual(self.backend.calls, [])
        self.assertFalse(os.path.exists(self.out))

    def test_nothing_reached_gives_origin_off_network_and_no_file(self):
        self.backend.temporary_count = 0
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {"OUTPUT_LINES": "tmp_1"})
        self.assertEqual(calls[0][1].code, "analysis.origin_off_network")
        self.assertEqual(len(self.backend.calls), 1)
        self.assertFalse(os.path.exists(self.out))

    def test_bad_mode_or_origin_refused_even_if_the_core_let_it_through(self):
        for extra in ({"mode": "bike"}, {"origin": {"x": 1, "y": 2}}, {"duration": {"value": 0, "unit": "min"}}):
            backend = FakeBackend([FakeLayer("n", geometry="Line")])
            _, calls = start(self.entry, backend, self.params(**extra))
            self.assertEqual(calls[0][1].code, "analysis.bad_params")
            self.assertEqual(backend.calls, [])

    def test_failure_of_either_step_leaves_no_file(self):
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(False, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {"OUTPUT_LINES": "tmp_1"})
        self.backend.finished(False, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assertFalse(os.path.exists(self.out))

    def test_cancel_during_the_second_step_leaves_no_file(self):
        g, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {"OUTPUT_LINES": "tmp_1"})
        self.assertTrue(os.path.exists(self.out))  # la seconde étape écrit
        g.cancel()
        self.assertTrue(self.backend.handle.cancelled)  # c'est la tâche en cours qui est arrêtée
        self.assertEqual(calls, [])
        self.backend.finished(False, {})
        self.assertEqual(calls[0][1].code, "qgis.cancelled")
        self.assertFalse(os.path.exists(self.out))

    def test_cancel_during_the_first_step_never_starts_the_second(self):
        g, calls = start(self.entry, self.backend, self.params())
        g.cancel()
        self.backend.finished(True, {"OUTPUT_LINES": "tmp_1"})
        self.assertEqual(calls[0][1].code, "qgis.cancelled")
        self.assertEqual(len(self.backend.calls), 1)

    def test_default_table_registers_the_isochrone(self):
        registry = gestures.GestureRegistry()
        analysis.register_all(registry, backend_factory=lambda: self.backend)
        self.assertIn("analysis.isochrone", registry.ids())


class ShortestPathTest(unittest.TestCase):
    """`network.shortest_path` : même contrat de réseau que l'isochrone, deux points accrochés, longueur
    lue sur la géométrie et durée lue sur le coût de l'algorithme (en heures), `analysis.no_path`."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "13-network.shortest_path.gpkg")
        self.entry = analysis.ALGORITHMS["network.shortest_path"]
        self.backend = FakeBackend(
            [
                FakeLayer("n", name="rues", geometry="Line"),
                FakeLayer("w", name="rues4326", crs="EPSG:4326", metric=False, geometry="Line"),
                FakeLayer("p", name="gares"),
                FakeLayer("r", vector=False),
            ],
            loaded_count=1,
        )

    def tearDown(self):
        self.dir.cleanup()

    def params(self, **extra):
        p = {
            "layer_id": "n",
            "start": {"x": 652100, "y": 6850100, "epsg": 2154},
            "end": {"x": 652400, "y": 6850400, "epsg": 2154},
            "mode": "walk",
            "out": self.out,
        }
        p.update(extra)
        p.setdefault("network", resolved_network(p["mode"]))
        return p

    def test_one_step_writes_the_file_and_gives_length_and_duration(self):
        _, calls = start(self.entry, self.backend, self.params())
        algo, p = self.backend.calls[0]
        self.assertEqual(algo, "native:shortestpathpointtopoint")
        self.assertEqual(p["STRATEGY"], 1)  # plus rapide
        self.assertEqual(p["DEFAULT_SPEED"], 5.0)
        self.assertEqual(p["START_POINT"], "652100.0,6850100.0 [EPSG:2154]")
        self.assertEqual(p["END_POINT"], "652400.0,6850400.0 [EPSG:2154]")
        self.assertEqual(p["OUTPUT"], self.out)
        self.assertEqual((p["SPEED_FIELD"], p["DIRECTION_FIELD"], p["DEFAULT_DIRECTION"]), ("", "", 2))
        self.assertEqual(len(self.backend.calls), 1)
        self.backend.finished(True, {"OUTPUT": self.out, "TRAVEL_COST": 0.12})  # coût en heures
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(
            result,
            {
                "layer_id": "out_1",
                "name": "13-network.shortest_path",
                "feature_count": 1,
                "crs": "EPSG:2154",
                "length": {"value": 600.0, "unit": "m"},
                "duration": {"value": 432.0, "unit": "s"},
            },
        )
        self.assertEqual(self.backend.length_call, "out_1")  # la longueur vient de la géométrie
        self.assertTrue(os.path.exists(self.out))

    def test_both_points_are_snapped_and_each_one_is_named_when_refused(self):
        start(self.entry, self.backend, self.params())
        self.assertEqual(self.backend.near_call, ("n", 652400.0, 6850400.0, 2154, 100.0))  # le dernier contrôlé
        os.remove(self.out)  # écrit par le lancement ci-dessus
        for key, word in (("start", "départ"), ("end", "arrivée")):
            backend = FakeBackend([FakeLayer("n", name="rues", geometry="Line")], loaded_count=1)

            def near(layer, x, y, epsg, radius, work_epsg=None):
                return (x, y) != (1.0, 2.0)

            backend.has_feature_near = near
            point = {"x": 1.0, "y": 2.0, "epsg": 2154}
            _, calls = start(self.entry, backend, self.params(**{key: point}))
            self.assertEqual(calls[0][1].code, "analysis.origin_off_network")
            self.assertIn(word.lower(), calls[0][1].message.lower())
            self.assertIn("rues", calls[0][1].message)
            self.assertEqual(backend.calls, [])
            self.assertFalse(os.path.exists(self.out))

    def test_tolerance_sets_the_snap_distance_of_both_points(self):
        seen = []
        backend = FakeBackend([FakeLayer("n", geometry="Line")], loaded_count=1)
        backend.has_feature_near = lambda layer, x, y, epsg, radius, work_epsg=None: seen.append(radius) or True
        start(self.entry, backend, self.params(network=resolved_network("walk", tolerance={"value": 1.5, "unit": "km"})))
        self.assertEqual(seen, [1500.0, 1500.0])

    def test_network_contract_changes_the_call(self):
        start(self.entry, self.backend, self.params(mode="car"))
        self.assertEqual(self.backend.calls[0][1]["DEFAULT_SPEED"], 50.0)
        backend = FakeBackend([FakeLayer("n", geometry="Line")])
        backend.layer("n").fields = [("vit", "Real"), ("sens", "String")]
        direction = {"field": "sens", "forward": "FT", "backward": "TF"}
        start(self.entry, backend, self.params(network=resolved_network("walk", speed_field="vit", direction=direction)))
        p = backend.calls[0][1]
        self.assertEqual((p["SPEED_FIELD"], p["DIRECTION_FIELD"], p["VALUE_FORWARD"], p["VALUE_BACKWARD"]), ("vit", "sens", "FT", "TF"))
        # Champ inconnu : refus avant lancement.
        backend = FakeBackend([FakeLayer("n", geometry="Line")])
        _, calls = start(self.entry, backend, self.params(network=resolved_network("walk", speed_field="absent")))
        self.assertEqual(calls[0][1].code, "analysis.unknown_field")
        self.assertEqual(backend.calls, [])

    def test_missing_network_contract_is_refused(self):
        params = self.params()
        del params["network"]
        _, calls = start(self.entry, self.backend, params)
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertEqual(self.backend.calls, [])

    def test_a_network_in_degrees_is_reprojected_first_and_both_points_follow(self):
        params = self.params(
            layer_id="w",
            work_epsg=2154,
            start={"x": 6.1, "y": 45.9, "epsg": 4326},
            end={"x": 6.2, "y": 45.8, "epsg": 2154},
        )
        _, calls = start(self.entry, self.backend, params)
        algo, p = self.backend.calls[0]
        self.assertEqual((algo, p["TARGET_CRS"], p["OUTPUT"]), ("native:reprojectlayer", "EPSG:2154", "TEMPORARY_OUTPUT"))
        self.assertEqual(self.backend.near_work, 2154)  # accrochage vérifié en mètres
        self.backend.finished(True, {"OUTPUT": "reprojete"})
        algo, p = self.backend.calls[1]
        self.assertEqual(algo, "native:shortestpathpointtopoint")
        self.assertEqual(p["INPUT"].lid, "reprojete")
        self.assertEqual(p["START_POINT"], "1006.1,2045.9 [EPSG:2154]")  # transformé par QGIS
        self.assertEqual(p["END_POINT"], "6.2,45.8 [EPSG:2154]")  # déjà dans le système de calcul
        self.assertEqual(p["OUTPUT"], self.out)
        self.backend.finished(True, {"OUTPUT": self.out, "TRAVEL_COST": 0.5})
        self.assertIsNone(calls[0][1])
        self.assertEqual(calls[0][0]["duration"], {"value": 1800.0, "unit": "s"})

    def test_a_metric_network_is_not_reprojected(self):
        start(self.entry, self.backend, self.params())
        self.assertIsNone(self.backend.transform_call)
        self.assertIsNone(self.backend.near_work)

    def test_degrees_without_a_work_system_and_non_line_layers_are_refused(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="w"))
        self.assertEqual(calls[0][1].code, "analysis.crs_not_metric")
        _, calls = start(self.entry, self.backend, self.params(layer_id="p"))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertIn("couche de lignes", calls[0][1].message)
        _, calls = start(self.entry, self.backend, self.params(layer_id="nope"))
        self.assertEqual(calls[0][1].code, "layer.not_found")
        self.assertEqual(self.backend.calls, [])

    def test_no_route_is_the_named_error_no_path_and_leaves_no_file(self):
        _, calls = start(self.entry, self.backend, self.params())
        self.assertTrue(os.path.exists(self.out))
        self.backend.finished(False, {})
        self.assertEqual(calls[0][1].code, "analysis.no_path")
        self.assertFalse(os.path.exists(self.out))

    def test_a_cancelled_run_is_a_cancellation_not_a_missing_path(self):
        g, calls = start(self.entry, self.backend, self.params())
        g.cancel()
        self.assertTrue(self.backend.handle.cancelled)
        self.backend.finished(False, {})
        self.assertEqual(calls[0][1].code, "qgis.cancelled")
        self.assertFalse(os.path.exists(self.out))

    def test_a_result_without_cost_or_with_several_lines_is_a_failure_not_a_guess(self):
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {"OUTPUT": self.out})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.backend.loaded_count = 2
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {"OUTPUT": self.out, "TRAVEL_COST": 0.1})
        self.assertEqual(calls[0][1].code, "analysis.failed")

    def test_bad_mode_or_point_refused_even_if_the_core_let_it_through(self):
        for extra in ({"mode": "bike"}, {"start": {"x": 1, "y": 2}}, {"end": None}):
            backend = FakeBackend([FakeLayer("n", geometry="Line")])
            _, calls = start(self.entry, backend, self.params(**extra))
            self.assertEqual(calls[0][1].code, "analysis.bad_params", extra)
            self.assertEqual(backend.calls, [])

    def test_the_isochrone_is_unchanged_and_the_table_is_valid(self):
        self.assertEqual(analysis.validate_table(), [])
        self.assertEqual(analysis.ALGORITHMS["analysis.isochrone"]["chain_version"], 2)
        self.assertNotIn("points", analysis.ALGORITHMS["analysis.isochrone"])
        self.assertEqual(analysis.ALGORITHMS["network.shortest_path"]["chain_version"], 1)
        self.assertTrue(analysis.derived_cancellable({"x": self.entry})["x"])
        bad = {"x": dict(self.entry, chain=[{"algorithm": "native:buffer", "translate": None, "on_failure": "oups"}])}
        self.assertTrue(any("on_failure" in e for e in analysis.validate_table(bad)))

    def test_the_command_is_registered(self):
        registry = gestures.GestureRegistry()
        analysis.register_all(registry, backend_factory=lambda: self.backend)
        self.assertIn("network.shortest_path", registry.ids())


class ReprojectTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "1-data.reproject.gpkg")
        self.entry = analysis.ALGORITHMS["data.reproject"]

    def tearDown(self):
        self.dir.cleanup()

    def params(self, **extra):
        p = {"layer_id": "w", "target_epsg": 2154, "out": self.out}
        p.update(extra)
        return p

    def backend(self, **kw):
        layers = [
            FakeLayer("w", crs="EPSG:4326", metric=False, count=5),
            FakeLayer("g", count=5),
            FakeLayer("r", name="mnt", vector=False),
        ]
        return FakeBackend(layers, loaded_count=5, **kw)

    def test_degrees_to_lambert_93_gives_a_new_layer(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params())
        algo, p = b.calls[0]
        self.assertEqual(algo, "native:reprojectlayer")
        self.assertEqual(p["INPUT"].lid, "w")  # la couche d'origine n'est que lue
        self.assertEqual(p["TARGET_CRS"], "EPSG:2154")
        self.assertFalse(p["CONVERT_CURVED_GEOMETRIES"])
        self.assertNotIn("OPERATION", p)  # réglages de transformation du projet
        self.assertEqual(p["OUTPUT"], self.out)  # exactement le fichier du noyau
        b.finished(True, {})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(
            result, {"layer_id": "out_1", "name": "1-data.reproject", "feature_count": 5, "crs": "EPSG:2154"}
        )

    def test_same_system_copies_the_layer(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params(layer_id="g"))
        self.assertEqual(b.calls[0][1]["TARGET_CRS"], "EPSG:2154")
        b.finished(True, {})
        self.assertEqual(calls[0][0]["crs"], "EPSG:2154")

    def test_degrees_are_accepted_and_metres_to_wgs84_too(self):
        b = self.backend(loaded_crs="EPSG:4326")
        _, calls = start(self.entry, b, self.params(layer_id="g", target_epsg=4326))
        self.assertEqual(b.calls[0][1]["TARGET_CRS"], "EPSG:4326")
        b.finished(True, {})
        self.assertEqual(calls[0][0]["crs"], "EPSG:4326")

    def test_unknown_target_launches_nothing_and_names_the_code(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params(target_epsg=99999))
        error = calls[0][1]
        self.assertEqual(error.code, "data.unknown_crs")
        self.assertIn("EPSG:99999", error.message)
        self.assertEqual(b.known_calls, [99999])
        self.assertEqual(b.calls, [])
        self.assertFalse(os.path.exists(self.out))

    def test_unknown_layer_and_raster_refused(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params(layer_id="nope"))
        self.assertEqual(calls[0][1].code, "layer.not_found")
        _, calls = start(self.entry, b, self.params(layer_id="r"))
        self.assertEqual(calls[0][1].code, "layer.not_vector")
        self.assertEqual(b.calls, [])

    def test_bad_code_refused_even_if_the_core_let_it_through(self):
        for bad in (None, -2154, 0, 2154.5, "2154", True):
            b = self.backend()
            _, calls = start(self.entry, b, self.params(target_epsg=bad))
            self.assertEqual(calls[0][1].code, "analysis.bad_params", bad)
            self.assertEqual(b.calls, [])

    def test_cancellation_leaves_no_file(self):
        b = self.backend()
        g, calls = start(self.entry, b, self.params())
        g.cancel()
        self.assertTrue(b.handle.cancelled)
        b.finished(False, {})
        self.assertEqual(calls[0][1].code, "qgis.cancelled")
        self.assertFalse(os.path.exists(self.out))

    def test_failure_leaves_no_file(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params())
        b.finished(False, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assertFalse(os.path.exists(self.out))

    def test_default_table_registers_the_reprojection(self):
        registry = gestures.GestureRegistry()
        analysis.register_all(registry, backend_factory=lambda: self.backend())
        self.assertIn("data.reproject", registry.ids())

    def test_a_metric_analysis_on_the_layer_in_degrees_is_still_refused(self):
        b = self.backend()
        _, calls = start(
            analysis.ALGORITHMS["analysis.buffer"],
            b,
            {"layer_id": "w", "distance": {"value": 500, "unit": "m"}, "out": self.out, "work_epsg": 4326},
        )
        self.assertEqual(calls[0][1].code, "analysis.crs_not_metric")
        self.assertIn("reprojetez", calls[0][1].message)
        self.assertEqual(b.calls, [])


class ConvertTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.entry = analysis.ALGORITHMS["data.convert"]

    def tearDown(self):
        self.dir.cleanup()

    def out(self, ext):
        return os.path.join(self.dir.name, "2-data.convert" + ext)

    def params(self, fmt="gpkg", ext=None, **extra):
        p = {"layer_id": "g", "format": fmt, "out": self.out(ext or "." + fmt)}
        p.update(extra)
        return p

    def backend(self, **kw):
        layers = [
            FakeLayer("g", count=5),
            FakeLayer("r", name="mnt", vector=False),
            FakeLayer("t", name="table", geometry="NoGeometry"),
            FakeLayer("m", name="mixte", geometry="Unknown geometry"),
        ]
        return FakeBackend(layers, loaded_count=5, **kw)

    def test_a_shapefile_needs_a_single_geometry_type(self):
        for lid in ("t", "m"):
            b = self.backend()
            _, calls = start(self.entry, b, self.params("shp", layer_id=lid))
            error = calls[0][1]
            self.assertEqual(error.code, "analysis.bad_params", lid)
            self.assertIn("un seul type de géométrie", error.message)
            self.assertEqual(b.calls, [])
            # Le GeoPackage et le GeoJSON les prennent.
            for fmt in ("gpkg", "geojson"):
                b = self.backend()
                _, calls = start(self.entry, b, self.params(fmt, layer_id=lid))
                b.finished(True, {})
                self.assertIsNone(calls[0][1], (lid, fmt))

    def test_a_file_in_another_format_is_a_named_error_and_is_removed(self):
        b = self.backend()
        b.driver = "GeoJSON"
        _, calls = start(self.entry, b, self.params("shp"))
        b.finished(True, {})
        error = calls[0][1]
        self.assertEqual(error.code, "data.format_mismatch")
        self.assertIn("shp", error.message)
        self.assert_no_file_left()

    def test_other_algorithms_keep_the_system_encoding(self):
        b = self.backend()
        start(analysis.ALGORITHMS["data.reproject"], b,
              {"layer_id": "g", "target_epsg": 4326, "out": self.out(".gpkg")})
        self.assertEqual(b.encodings, [None])

    def test_each_format_writes_the_file_dictated_by_the_core(self):
        for fmt in ("gpkg", "shp", "geojson"):
            with self.subTest(fmt=fmt):
                b = self.backend()
                _, calls = start(self.entry, b, self.params(fmt))
                algo, p = b.calls[0]
                self.assertEqual(algo, "native:extractbyexpression")
                self.assertEqual(p["INPUT"].lid, "g")  # la couche d'origine n'est que lue
                self.assertEqual(p["EXPRESSION"], "TRUE")  # toutes les entités, copiées
                self.assertEqual(b.encodings, ["UTF-8"])  # textes en UTF-8, quel que soit le système
                self.assertEqual(p["OUTPUT"], self.out("." + fmt))  # exactement le fichier du noyau
                b.finished(True, {})
                result, error = calls[0]
                self.assertIsNone(error)
                self.assertEqual(
                    result, {"file": self.out("." + fmt), "format": fmt, "feature_count": 5}
                )
                # Le fichier est relu à part, jamais ajouté au projet.
                self.assertEqual(b.counted, self.out("." + fmt))
                self.assertFalse(hasattr(b, "loaded"))

    def test_an_extension_that_disagrees_with_the_format_launches_nothing(self):
        for fmt, ext in (("shp", ".gpkg"), ("gpkg", ".shp"), ("xlsx", ".xlsx"), (None, ".gpkg")):
            b = self.backend()
            _, calls = start(self.entry, b, self.params(fmt, ext=ext))
            self.assertEqual(calls[0][1].code, "analysis.bad_params", fmt)
            self.assertEqual(b.calls, [])

    def test_unknown_layer_and_raster_refused(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params(layer_id="nope"))
        self.assertEqual(calls[0][1].code, "layer.not_found")
        _, calls = start(self.entry, b, self.params(layer_id="r"))
        self.assertEqual(calls[0][1].code, "layer.not_vector")
        self.assertEqual(b.calls, [])

    def write_companions(self):
        for ext in (".shx", ".dbf", ".prj", ".cpg", ".qix"):
            with open(self.out(ext), "wb") as f:
                f.write(b"x")

    def assert_no_file_left(self):
        self.assertEqual([n for n in os.listdir(self.dir.name) if n.startswith("2-data.convert")], [])

    def test_a_failed_shapefile_leaves_no_companion(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params("shp"))
        self.write_companions()
        b.finished(False, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assert_no_file_left()

    def test_a_cancelled_shapefile_leaves_no_companion(self):
        b = self.backend()
        g, calls = start(self.entry, b, self.params("shp"))
        self.write_companions()
        g.cancel()
        self.assertTrue(b.handle.cancelled)
        b.finished(False, {})
        self.assertEqual(calls[0][1].code, "qgis.cancelled")
        self.assert_no_file_left()

    def test_an_unreadable_file_is_a_failure_and_is_removed(self):
        b = self.backend(loadable=False)
        _, calls = start(self.entry, b, self.params("geojson"))
        b.finished(True, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assert_no_file_left()

    def test_default_table_registers_the_conversion(self):
        registry = gestures.GestureRegistry()
        analysis.register_all(registry, backend_factory=lambda: self.backend())
        self.assertIn("data.convert", registry.ids())


class RasterSource:
    """Raster ouvert à part par la doublure : son système (None s'il n'en a pas)."""

    def __init__(self, path, crs):
        self.path, self.crs = path, crs


class RasterBackend(FakeBackend):
    """Doublure du genre d'entrée `raster` : sources lisibles et leur système, GeoTIFF relu."""

    def __init__(self, sources, written_epsg=2154, written_readable=True, **kw):
        super().__init__(**kw)
        self.sources, self.written_epsg, self.written_readable = sources, written_epsg, written_readable
        self.added = []

    def raster_source(self, path):
        name = os.path.basename(path)
        return RasterSource(path, self.sources[name]) if name in self.sources else None

    def raster_crs(self, layer):
        return layer.crs

    def same_crs(self, layer, epsg):
        return layer.crs == "EPSG:%d" % epsg

    def raster_extent(self, layer):
        self.extent_of = getattr(self, "extent_of", []) + [layer.path]
        return "100.0,300.0,200.0,400.0 [%s]" % layer.crs

    def read_written_raster(self, path):
        if not self.written_readable or not os.path.exists(path):
            return False
        return self.written_epsg

    def load_output(self, path, name):  # jamais appelé : le noyau dicte l'ouverture
        self.added.append(path)
        return None


class ConvertRasterTest(unittest.TestCase):
    """`data.convert_raster` (epic 10, entrée 30) : genre d'entrée `raster`, sortie GeoTIFF."""

    SOURCES = {"dalle.asc": None, "dalle-2154.asc": "EPSG:2154", "mnt.img": "EPSG:32632"}

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "1-data.convert_raster.tif")
        self.entry = analysis.ALGORITHMS["data.convert_raster"]
        for name in list(self.SOURCES) + ["texte.txt"]:
            with open(os.path.join(self.dir.name, name), "wb") as f:
                f.write(b"ncols 2")
        self.originals = {n: self.read(n) for n in self.SOURCES}

    def tearDown(self):
        self.dir.cleanup()

    def read(self, name):
        with open(os.path.join(self.dir.name, name), "rb") as f:
            return f.read()

    def src(self, name):
        return os.path.join(self.dir.name, name)

    def params(self, name="dalle.asc", **extra):
        p = {"raster": self.src(name), "out": self.out}
        p.update(extra)
        return p

    def backend(self, **kw):
        return RasterBackend(self.SOURCES, **kw)

    def assert_no_output(self):
        self.assertEqual([n for n in os.listdir(self.dir.name) if n.startswith("1-data.convert_raster")], [])

    def test_the_row_is_a_fixed_warp_to_float32_minus_9999_first_band(self):
        self.assertEqual(self.entry["algorithm"], "gdal:warpreproject")
        b = self.backend()
        _, calls = start(self.entry, b, self.params(assign_epsg=2154))
        algorithm, params = b.calls[0]
        self.assertEqual(algorithm, "gdal:warpreproject")
        self.assertEqual(params["INPUT"], self.src("dalle.asc"))
        self.assertEqual(params["OUTPUT"], self.out)
        self.assertEqual(params["SOURCE_CRS"], "EPSG:2154")
        # Jamais de reprojection ni de grille imposée : celle de la source, au plus proche voisin.
        self.assertIsNone(params["TARGET_CRS"])
        self.assertIsNone(params["TARGET_RESOLUTION"])
        self.assertIsNone(params["TARGET_EXTENT"])
        self.assertEqual(params["RESAMPLING"], 0)
        self.assertEqual(params["DATA_TYPE"], 6)  # Float32 sous QGIS 3.44
        self.assertEqual(params["NODATA"], -9999)
        self.assertEqual(params["EXTRA"], "-srcband 1 -dstband 1")
        b.finished(True, {"OUTPUT": self.out})
        self.assertEqual(calls, [({"file": self.out, "epsg": 2154}, None)])
        # Le GeoTIFF n'entre pas au projet : le noyau dicte `layer.open_raster`.
        self.assertEqual(b.added, [])

    def test_a_source_with_a_system_keeps_it_and_no_source_crs_is_sent(self):
        b = self.backend(written_epsg=32632)
        _, calls = start(self.entry, b, self.params("mnt.img"))
        self.assertIsNone(b.calls[0][1]["SOURCE_CRS"])
        b.finished(True, {})
        self.assertEqual(calls[0][0], {"file": self.out, "epsg": 32632})

    def test_the_same_system_declared_again_is_accepted(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params("dalle-2154.asc", assign_epsg=2154))
        self.assertEqual(len(b.calls), 1)

    def test_another_system_is_refused_never_reprojected(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params("mnt.img", assign_epsg=2154))
        error = calls[0][1]
        self.assertEqual(error.code, "analysis.bad_params")
        self.assertIn("EPSG:32632", error.message)
        self.assertIn("mnt.img", error.message)
        self.assertNotIn(self.dir.name, error.message)
        self.assertEqual(b.calls, [])
        self.assert_no_output()

    def test_an_unknown_code_is_refused_before_any_launch(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params(assign_epsg=99999))
        self.assertEqual(calls[0][1].code, "data.unknown_crs")
        self.assertIn("EPSG:99999", calls[0][1].message)
        self.assertEqual(b.calls, [])

    def test_a_source_without_a_system_and_no_code_gives_a_tif_without_epsg(self):
        b = self.backend(written_epsg=None)
        _, calls = start(self.entry, b, self.params())
        b.finished(True, {})
        self.assertEqual(calls[0][0], {"file": self.out, "epsg": None})

    def test_a_missing_or_unreadable_file_is_named_without_its_folder(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params("absent.asc"))
        self.assertEqual(calls[0][1].code, "layer.not_found")
        self.assertIn("absent.asc", calls[0][1].message)
        self.assertNotIn(self.dir.name, calls[0][1].message)
        _, calls = start(self.entry, b, self.params("texte.txt"))
        self.assertEqual(calls[0][1].code, "layer.invalid_source")
        self.assertIn("texte.txt", calls[0][1].message)
        self.assertEqual(b.calls, [])

    def test_a_failure_or_a_cancellation_leaves_no_partial_tif(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params())
        with open(self.out + ".aux.xml", "wb") as f:
            f.write(b"x")
        b.finished(False, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assert_no_output()
        g, calls = start(self.entry, b, self.params())
        g.cancel()
        self.assertTrue(b.handle.cancelled)
        b.finished(False, {})
        self.assertEqual(calls[0][1].code, "qgis.cancelled")
        self.assert_no_output()

    def test_an_unreadable_tif_is_a_failure_and_is_removed(self):
        b = self.backend(written_readable=False)
        _, calls = start(self.entry, b, self.params())
        b.finished(True, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assert_no_output()

    def test_the_original_is_never_written(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params(assign_epsg=2154))
        b.finished(True, {})
        for name, before in self.originals.items():
            self.assertEqual(self.read(name), before, name)

    def test_default_table_registers_the_conversion(self):
        registry = gestures.GestureRegistry()
        analysis.register_all(registry, backend_factory=lambda: self.backend())
        self.assertIn("data.convert_raster", registry.ids())


class ReprojectWorkTest(unittest.TestCase):
    """`raster.reproject_work` (ticket 33, seconde moitié) : reprojection fixe d'un MNT en degrés vers
    le système en mètres que le noyau a choisi."""

    SOURCES = {"mnt-4326.tif": "EPSG:4326", "classes-4326.tif": "EPSG:4326", "mnt-32632.tif": "EPSG:32632",
               "sans.tif": None}

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "1-raster.reproject_work.tif")
        self.entry = analysis.ALGORITHMS["raster.reproject_work"]
        for name in self.SOURCES:
            with open(os.path.join(self.dir.name, name), "wb") as f:
                f.write(b"II*")
        self.originals = {n: self.read(n) for n in self.SOURCES}

    def tearDown(self):
        self.dir.cleanup()

    def read(self, name):
        with open(os.path.join(self.dir.name, name), "rb") as f:
            return f.read()

    def src(self, name):
        return os.path.join(self.dir.name, name)

    def params(self, name="mnt-4326.tif", work_epsg=32632):
        return {"raster": self.src(name), "work_epsg": work_epsg, "out": self.out}

    def backend(self, **kw):
        b = RasterBackend(self.SOURCES, written_epsg=32632, **kw)
        b.known = {2154, 32631, 32632, 4326}
        return b

    def test_the_row_is_a_fixed_warp_to_the_core_system(self):
        self.assertEqual(self.entry["algorithm"], "gdal:warpreproject")
        b = self.backend()
        _, calls = start(self.entry, b, self.params())
        algorithm, p = b.calls[0]
        self.assertEqual(algorithm, "gdal:warpreproject")
        self.assertEqual(p["INPUT"], self.src("mnt-4326.tif"))
        self.assertEqual(p["OUTPUT"], self.out)
        self.assertEqual(p["TARGET_CRS"], "EPSG:32632")
        self.assertIsNone(p["SOURCE_CRS"])
        self.assertIsNone(p["TARGET_RESOLUTION"])  # cellule par défaut de gdalwarp
        self.assertIsNone(p["TARGET_EXTENT"])
        self.assertEqual(p["DATA_TYPE"], 6)
        self.assertEqual(p["NODATA"], -9999)
        self.assertEqual(p["EXTRA"], "-srcband 1 -dstband 1")
        b.finished(True, {"OUTPUT": self.out})
        self.assertEqual(calls, [({"file": self.out, "epsg": 32632}, None)])
        self.assertEqual(b.added, [])

    def test_the_resampling_is_the_one_the_core_gave_never_guessed(self):
        for name, index in (("bilinear", 1), ("nearest", 0)):
            for source in ("mnt-4326.tif", "classes-4326.tif"):
                b = self.backend()
                start(self.entry, b, dict(self.params(source), resampling=name))
                self.assertEqual(b.calls[0][1]["RESAMPLING"], index, (name, source))
        b = self.backend()
        start(self.entry, b, self.params())  # ligne sans `resampling` : bilinéaire
        self.assertEqual(b.calls[0][1]["RESAMPLING"], 1)
        b = self.backend()
        _, calls = start(self.entry, b, dict(self.params(), resampling="cubic"))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertEqual(b.calls, [])

    def test_the_raster_own_system_is_refused_never_an_identity(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params("mnt-32632.tif"))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertIn("EPSG:32632", calls[0][1].message)
        self.assertNotIn(self.dir.name, calls[0][1].message)
        self.assertEqual(b.calls, [])

    def test_a_non_metric_unknown_or_missing_target_is_refused_before_launch(self):
        for work, code in ((4326, "analysis.crs_not_metric"), (99999, "data.unknown_crs"),
                           (0, "analysis.bad_params"), (None, "analysis.bad_params")):
            b = self.backend()
            _, calls = start(self.entry, b, self.params(work_epsg=work))
            self.assertEqual(calls[0][1].code, code, work)
            self.assertEqual(b.calls, [])
        b = self.backend()
        _, calls = start(self.entry, b, self.params("sans.tif"))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertEqual(b.calls, [])

    def test_a_failure_or_a_cancellation_leaves_no_partial_file(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params())
        with open(self.out, "wb") as f:
            f.write(b"x")
        b.finished(False, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assertFalse(os.path.exists(self.out))
        g, calls = start(self.entry, b, self.params())
        with open(self.out, "wb") as f:
            f.write(b"x")
        g.cancel()
        b.finished(False, {})
        self.assertEqual(calls[0][1].code, "qgis.cancelled")
        self.assertFalse(os.path.exists(self.out))

    def test_the_original_is_never_written(self):
        b = self.backend()
        start(self.entry, b, self.params())
        b.finished(True, {})
        for name, before in self.originals.items():
            self.assertEqual(self.read(name), before, name)

    def test_default_table_registers_the_reprojection(self):
        registry = gestures.GestureRegistry()
        analysis.register_all(registry, backend_factory=lambda: self.backend())
        self.assertIn("raster.reproject_work", registry.ids())


STATS_HEADER = ["cat", "count", "unique", "min", "max", "range", "sum", "mean"]


class StatisticsByCategoryTest(unittest.TestCase):
    """Statistiques par catégorie : un tableau CSV sans géométrie, jamais ajouté au projet ; avec
    `sum_field`, le champ est d'abord préparé (nuls à 0) pour que le décompte reste exact."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "2-analysis.statistics_by_category.csv")
        self.entry = analysis.ALGORITHMS["analysis.statistics_by_category"]
        layer = FakeLayer("z", name="parcelles", geometry="Polygon")
        layer.fields = [("zonage", "String"), ("surface", "Real"), ("niveau", "Integer64"), ("liste", "StringList")]
        self.backend = FakeBackend([layer, FakeLayer("r", vector=False)])

    def tearDown(self):
        self.dir.cleanup()

    def params(self, **extra):
        p = {"layer_id": "z", "category_field": "zonage", "out": self.out}
        p.update(extra)
        return p

    def test_counts_per_category_in_one_pass(self):
        self.backend.table = (["zonage", "count"], [["U", "5"], ["N", "3"], ["", "1"]], 3)
        _, calls = start(self.entry, self.backend, self.params())
        self.assertEqual(len(self.backend.calls), 1)
        algo, p = self.backend.calls[0]
        self.assertEqual(algo, "qgis:statisticsbycategories")
        self.assertEqual(p["INPUT"].lid, "z")
        self.assertEqual(p["CATEGORIES_FIELD_NAME"], ["zonage"])
        self.assertNotIn("VALUES_FIELD_NAME", p)
        self.assertEqual(p["OUTPUT"], self.out)
        self.backend.finished(True, {})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(sorted(result), ["file", "rows", "truncated"])
        self.assertEqual(result["file"], self.out)
        self.assertFalse(result["truncated"])
        self.assertEqual(
            result["rows"],
            [
                {"label": "U", "values": {"count": {"value": 5.0, "unit": "entités"}}},
                {"label": "N", "values": {"count": {"value": 3.0, "unit": "entités"}}},
                {"label": "3", "values": {"count": {"value": 1.0, "unit": "entités"}}},  # catégorie nulle : le rang
            ],
        )
        self.assertEqual(self.table_limit(), 100)

    def table_limit(self):
        return self.backend.table_call[1]

    def test_the_table_is_never_added_to_the_project(self):
        self.backend.table = (["zonage", "count"], [["U", "5"]], 1)
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {})
        self.assertIsNone(calls[0][1])
        self.assertFalse(hasattr(self.backend, "loaded"))
        self.assertTrue(os.path.exists(self.out))

    def test_a_sum_prepares_the_field_with_nulls_at_zero_then_runs_the_statistics(self):
        self.backend.table = (STATS_HEADER, [["U", "5", "5", "1", "9", "8", "41.5", "8.3"]], 1)
        _, calls = start(self.entry, self.backend, self.params(sum_field="surface"))
        algo, first = self.backend.calls[0]
        self.assertEqual(algo, "native:fieldcalculator")
        self.assertEqual(first["INPUT"].lid, "z")
        self.assertEqual(first["FORMULA"], 'coalesce("surface", 0)')
        self.assertEqual(first["OUTPUT"], "TEMPORARY_OUTPUT")
        self.backend.finished(True, {"OUTPUT": "preparee"})
        algo, second = self.backend.calls[1]
        self.assertEqual(algo, "qgis:statisticsbycategories")
        self.assertEqual(second["INPUT"].lid, "preparee")
        self.assertEqual(second["VALUES_FIELD_NAME"], first["FIELD_NAME"])
        self.assertEqual(second["OUTPUT"], self.out)
        self.backend.finished(True, {})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(
            result["rows"],
            [{"label": "U", "values": {"count": {"value": 5.0, "unit": "entités"}, "sum": {"value": 41.5, "unit": None}}}],
        )

    def test_the_field_name_is_quoted_in_the_preparation(self):
        self.backend.layer("z").fields.append(('a"b', "Real"))
        start(self.entry, self.backend, self.params(sum_field='a"b'))
        self.assertEqual(self.backend.calls[0][1]["FORMULA"], 'coalesce("a""b", 0)')

    def test_columns_are_read_by_place_not_by_name(self):
        # La catégorie porte le nom du champ de l'utilisateur : même s'il s'appelle « sum » ou « count ».
        self.backend.table = (["sum", "count"], [["x", "2"]], 1)
        _, calls = start(self.entry, self.backend, self.params(category_field="zonage"))
        self.backend.finished(True, {})
        self.assertIsNone(calls[0][1])
        self.assertEqual(calls[0][0]["rows"][0]["values"]["count"]["value"], 2.0)

    def test_unexpected_columns_fail_cleanly_without_a_file(self):
        self.backend.table = (["zonage", "total"], [["U", "5"]], 1)
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assertFalse(os.path.exists(self.out))

    def test_more_than_100_categories_are_truncated(self):
        rows = [[str(i), "1"] for i in range(150)]
        self.backend.table = (["zonage", "count"], rows, 150)
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {})
        result, _ = calls[0]
        self.assertEqual(len(result["rows"]), 100)
        self.assertTrue(result["truncated"])

    def test_a_non_numeric_sum_field_is_refused_before_any_write(self):
        for bad in ("zonage", "liste"):
            _, calls = start(self.entry, self.backend, self.params(sum_field=bad))
            self.assertEqual(calls[0][1].code, "analysis.bad_params", bad)
        self.assertEqual(self.backend.calls, [])
        self.assertFalse(os.path.exists(self.out))

    def test_an_integer_sum_field_is_numeric(self):
        start(self.entry, self.backend, self.params(sum_field="niveau"))
        self.assertEqual(len(self.backend.calls), 1)

    def test_unknown_fields_are_refused(self):
        for extra in ({"category_field": "absent"}, {"sum_field": "absent"}):
            _, calls = start(self.entry, self.backend, self.params(**extra))
            self.assertEqual(calls[0][1].code, "analysis.unknown_field", extra)
        self.assertEqual(self.backend.calls, [])

    def test_a_raster_and_an_unknown_layer_are_refused(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="r"))
        self.assertEqual(calls[0][1].code, "layer.not_vector")
        _, calls = start(self.entry, self.backend, self.params(layer_id="nope"))
        self.assertEqual(calls[0][1].code, "layer.not_found")

    def test_a_failed_algorithm_leaves_no_file(self):
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(False, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assertFalse(os.path.exists(self.out))

    def test_cancelling_stops_the_running_task(self):
        g, calls = start(self.entry, self.backend, self.params())
        g.cancel()
        self.assertTrue(self.backend.handle.cancelled)
        self.backend.finished(False, {})
        self.assertEqual(calls[0][1].code, "qgis.cancelled")
        self.assertFalse(os.path.exists(self.out))

    def test_the_chain_is_registered_and_cancellable(self):
        self.assertEqual(self.entry["chain_version"], 1)
        self.assertEqual(analysis.validate_table(), [])
        self.assertTrue(analysis.derived_cancellable(analysis.ALGORITHMS)["analysis.statistics_by_category"])

    def test_a_missing_algorithm_makes_the_command_unavailable(self):
        self.backend.missing_algorithms = {"qgis:statisticsbycategories"}
        available = analysis.available_chains(analysis.ALGORITHMS, self.backend)
        self.assertNotIn("analysis.statistics_by_category", available)
        self.assertIn("analysis.buffer", available)
        self.backend.missing_algorithms = {"native:fieldcalculator"}
        available = analysis.available_chains(analysis.ALGORITHMS, self.backend)
        self.assertNotIn("analysis.statistics_by_category", available)


class SumLineLengthsTest(unittest.TestCase):
    """Longueurs de lignes par polygone : une couche de polygones avec un champ de longueur en mètres ;
    une couche en degrés est reprojetée d'abord vers `work_epsg` ; les lignes sont celles de la seconde couche."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "3-analysis.sum_line_lengths.gpkg")
        self.entry = analysis.ALGORITHMS["analysis.sum_line_lengths"]
        self.backend = FakeBackend(
            [
                FakeLayer("c", name="communes", geometry="Polygon", fields=("nom",)),
                FakeLayer("w", name="communes_wgs", crs="EPSG:4326", metric=False, geometry="Polygon", fields=("nom",)),
                FakeLayer("l", name="routes", geometry="Line"),
                FakeLayer("g", name="gares"),
                FakeLayer("r", vector=False),
            ],
            loaded_count=3,
        )
        self.backend.out_fields = ("nom", "length_m", "line_count")
        self.backend.numbers = [("Nord", 6206.0), ("Sud", 3885.5), ("Vide", 0.0)]

    def tearDown(self):
        self.dir.cleanup()

    def params(self, **extra):
        p = {"layer_id": "c", "lines_layer_id": "l", "label_field": "nom", "out": self.out}
        p.update(extra)
        return p

    def test_a_metric_layer_is_measured_without_reprojection(self):
        _, calls = start(self.entry, self.backend, self.params())
        self.assertEqual(len(self.backend.calls), 1)
        algo, p = self.backend.calls[0]
        self.assertEqual(algo, "native:sumlinelengths")
        self.assertEqual((p["POLYGONS"].lid, p["LINES"].lid), ("c", "l"))
        self.assertEqual(p["OUTPUT"], self.out)
        self.backend.finished(True, {})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(
            result,
            {
                "layer_id": "out_1", "name": "3-analysis.sum_line_lengths", "feature_count": 3, "crs": "EPSG:2154",
                "rows": [
                    {"label": "Nord", "values": {"length": {"value": 6206.0, "unit": "m"}}},
                    {"label": "Sud", "values": {"length": {"value": 3885.5, "unit": "m"}}},
                    {"label": "Vide", "values": {"length": {"value": 0.0, "unit": "m"}}},
                ],
                "truncated": False,
            },
        )
        self.assertEqual(self.backend.numbers_call, ("out_1", p["LEN_FIELD"], "nom", 100))

    def test_kilometers_divide_the_values_by_1000(self):
        _, calls = start(self.entry, self.backend, self.params(unit="km"))
        self.backend.finished(True, {})
        rows = calls[0][0]["rows"]
        self.assertEqual(rows[0]["values"]["length"], {"value": 6.206, "unit": "km"})
        self.assertEqual(rows[2]["values"]["length"], {"value": 0.0, "unit": "km"})  # polygone sans ligne : 0, présent

    def test_the_layer_keeps_the_length_in_meters_whatever_the_unit(self):
        start(self.entry, self.backend, self.params(unit="km"))
        self.assertEqual(self.backend.calls[0][0], "native:sumlinelengths")  # pas d'étape de conversion

    def test_a_layer_in_degrees_is_reprojected_first_into_the_work_system(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="w", work_epsg=2154))
        algo, p = self.backend.calls[0]
        self.assertEqual((algo, p["TARGET_CRS"]), ("native:reprojectlayer", "EPSG:2154"))
        self.assertEqual(p["OUTPUT"], "TEMPORARY_OUTPUT")
        self.backend.finished(True, {"OUTPUT": "reprojetee"})
        algo, p = self.backend.calls[1]
        self.assertEqual(algo, "native:sumlinelengths")
        self.assertEqual((p["POLYGONS"].lid, p["LINES"].lid), ("reprojetee", "l"))
        self.assertEqual(p["OUTPUT"], self.out)
        self.backend.finished(True, {})
        self.assertIsNone(calls[0][1])

    def test_without_work_crs_a_layer_in_degrees_is_refused(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="w"))
        self.assertEqual(calls[0][1].code, "analysis.crs_not_metric")
        self.assertEqual(self.backend.calls, [])

    def test_a_work_system_not_in_meters_or_unknown_is_refused(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="w", work_epsg=4326))
        self.assertEqual(calls[0][1].code, "analysis.crs_not_metric")
        _, calls = start(self.entry, self.backend, self.params(layer_id="w", work_epsg=99999))
        self.assertEqual(calls[0][1].code, "data.unknown_crs")
        self.assertEqual(self.backend.calls, [])

    def test_the_polygon_layer_must_be_polygons_and_the_other_lines(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="g"))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        _, calls = start(self.entry, self.backend, self.params(lines_layer_id="g"))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        _, calls = start(self.entry, self.backend, self.params(lines_layer_id="c"))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertEqual(self.backend.calls, [])
        self.assertFalse(os.path.exists(self.out))

    def test_the_same_layer_twice_and_an_unknown_layer_are_refused(self):
        _, calls = start(self.entry, self.backend, self.params(lines_layer_id="c"))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        _, calls = start(self.entry, self.backend, self.params(lines_layer_id="nope"))
        self.assertEqual(calls[0][1].code, "layer.not_found")
        _, calls = start(self.entry, self.backend, self.params(lines_layer_id="r"))
        self.assertEqual(calls[0][1].code, "layer.not_vector")

    def test_the_label_field_is_optional_and_checked(self):
        p = self.params()
        del p["label_field"]
        _, calls = start(self.entry, self.backend, p)
        self.backend.finished(True, {})
        self.assertIsNone(calls[0][1])
        self.assertIsNone(self.backend.numbers_call[2])
        _, calls = start(self.entry, self.backend, self.params(label_field="absent"))
        self.assertEqual(calls[0][1].code, "analysis.unknown_field")

    def test_more_than_100_polygons_are_truncated_but_the_layer_keeps_all(self):
        self.backend.numbers = [(str(i), 1.0) for i in range(150)]
        self.backend.loaded_count = 150
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {})
        result, _ = calls[0]
        self.assertEqual(len(result["rows"]), 100)
        self.assertTrue(result["truncated"])
        self.assertEqual(result["feature_count"], 150)

    def test_a_layer_without_the_length_field_fails_cleanly(self):
        self.backend.out_fields = ("nom",)
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")

    def test_the_chain_is_registered_cancellable_and_work_crs_goes_with_the_reprojection(self):
        self.assertEqual(self.entry["chain_version"], 1)
        self.assertEqual(self.entry["work_crs"], analysis.WORK_EPSG)
        self.assertEqual(analysis.validate_table(), [])
        self.assertTrue(analysis.derived_cancellable(analysis.ALGORITHMS)["analysis.sum_line_lengths"])


class AreaTest(unittest.TestCase):
    """Surface des entités : un champ `area_m2` ou `area_ha` (formule fixe, plane) sur une couche
    nouvelle ; une couche en degrés est reprojetée d'abord vers `work_epsg`."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "7-analysis.area.gpkg")
        self.entry = analysis.ALGORITHMS["analysis.area"]
        self.backend = FakeBackend(
            [
                FakeLayer("p", name="parcelles", geometry="Polygon", fields=("nom",)),
                FakeLayer("w", name="parcelles_wgs", crs="EPSG:4326", metric=False, geometry="Polygon"),
                FakeLayer("l", name="routes", geometry="Line"),
                FakeLayer("g", name="gares"),
                FakeLayer("r", vector=False),
            ],
            loaded_count=4,
        )
        self.backend.out_fields = ("nom", "area_m2", "area_ha")

    def tearDown(self):
        self.dir.cleanup()

    def params(self, **extra):
        p = {"layer_id": "p", "unit": "m2", "out": self.out}
        p.update(extra)
        return p

    def test_square_meters_use_the_fixed_planar_formula(self):
        _, calls = start(self.entry, self.backend, self.params())
        self.assertEqual(len(self.backend.calls), 1)
        algo, p = self.backend.calls[0]
        self.assertEqual(algo, "native:fieldcalculator")
        self.assertEqual((p["INPUT"].lid, p["FIELD_NAME"], p["FORMULA"]), ("p", "area_m2", "area($geometry)"))
        self.assertEqual(p["FIELD_TYPE"], 0)
        self.assertEqual(p["OUTPUT"], self.out)
        self.backend.finished(True, {})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(
            result,
            {"layer_id": "out_1", "name": "7-analysis.area", "feature_count": 4, "crs": "EPSG:2154",
             "field": "area_m2", "unit": "m2"},
        )

    def test_hectares_divide_by_10000_and_name_the_field_after_the_unit(self):
        _, calls = start(self.entry, self.backend, self.params(unit="ha"))
        _, p = self.backend.calls[0]
        self.assertEqual((p["FIELD_NAME"], p["FORMULA"]), ("area_ha", "area($geometry) / 10000"))
        self.backend.finished(True, {})
        self.assertEqual((calls[0][0]["field"], calls[0][0]["unit"]), ("area_ha", "ha"))

    def test_the_formula_is_never_the_ellipsoidal_one(self):
        for unit in ("m2", "ha"):
            start(self.entry, self.backend, self.params(unit=unit))
        for _, p in self.backend.calls:
            self.assertNotIn("$area", p["FORMULA"].replace("area($geometry)", ""))

    def test_a_layer_in_degrees_is_reprojected_first_into_the_work_system(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="w", work_epsg=2154))
        algo, p = self.backend.calls[0]
        self.assertEqual((algo, p["TARGET_CRS"]), ("native:reprojectlayer", "EPSG:2154"))
        self.assertEqual(p["OUTPUT"], "TEMPORARY_OUTPUT")
        self.backend.finished(True, {"OUTPUT": "reprojetee"})
        algo, p = self.backend.calls[1]
        self.assertEqual((algo, p["INPUT"].lid, p["OUTPUT"]), ("native:fieldcalculator", "reprojetee", self.out))
        self.backend.finished(True, {})
        self.assertIsNone(calls[0][1])

    def test_without_work_crs_a_layer_in_degrees_is_refused(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="w"))
        self.assertEqual(calls[0][1].code, "analysis.crs_not_metric")
        self.assertEqual(self.backend.calls, [])

    def test_a_work_system_not_in_meters_or_unknown_is_refused(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="w", work_epsg=4326))
        self.assertEqual(calls[0][1].code, "analysis.crs_not_metric")
        _, calls = start(self.entry, self.backend, self.params(layer_id="w", work_epsg=99999))
        self.assertEqual(calls[0][1].code, "data.unknown_crs")
        self.assertEqual(self.backend.calls, [])

    def test_lines_and_points_are_refused_before_any_launch(self):
        for layer in ("l", "g"):
            _, calls = start(self.entry, self.backend, self.params(layer_id=layer))
            self.assertEqual(calls[0][1].code, "analysis.bad_params")
        _, calls = start(self.entry, self.backend, self.params(layer_id="r"))
        self.assertEqual(calls[0][1].code, "layer.not_vector")
        _, calls = start(self.entry, self.backend, self.params(layer_id="nope"))
        self.assertEqual(calls[0][1].code, "layer.not_found")
        self.assertEqual(self.backend.calls, [])
        self.assertFalse(os.path.exists(self.out))

    def test_a_layer_without_the_area_field_fails_cleanly(self):
        self.backend.out_fields = ("nom",)
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")

    def test_the_chain_is_registered_cancellable_and_work_crs_goes_with_the_reprojection(self):
        self.assertEqual(self.entry["chain_version"], 1)
        self.assertEqual(self.entry["work_crs"], analysis.WORK_EPSG)
        self.assertEqual(analysis.validate_table(), [])
        self.assertTrue(analysis.derived_cancellable(analysis.ALGORITHMS)["analysis.area"])


class PrepareTest(unittest.TestCase):
    """Préparation d'un réseau : accrochage, découpe aux croisements, retrait des nulles, retrait des doublons,
    par des algorithmes `native:` seuls ; une couche en degrés est calculée dans `work_epsg` puis rendue dans son
    système."""

    CHAIN = (
        "native:snapgeometries",
        "native:splitwithlines",
        "native:removenullgeometries",
        "native:deleteduplicategeometries",
    )

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "14-network.prepare.gpkg")
        self.entry = analysis.ALGORITHMS["network.prepare"]
        self.backend = FakeBackend(
            [
                FakeLayer("c", name="chemins", geometry="Line"),
                FakeLayer("w", name="chemins_wgs", crs="EPSG:4326", metric=False, geometry="Line"),
                FakeLayer("p", name="parcelles", geometry="Polygon"),
                FakeLayer("g", name="gares"),
                FakeLayer("r", vector=False),
            ],
            loaded_count=12,
        )

    def tearDown(self):
        self.dir.cleanup()

    def params(self, **extra):
        p = {"layer_id": "c", "tolerance": {"value": 1.0, "unit": "m"}, "out": self.out}
        p.update(extra)
        return p

    def run_chain(self, steps, **extra):
        _, calls = start(self.entry, self.backend, self.params(**extra))
        for _ in range(steps):
            self.backend.finished(True, {"OUTPUT": "temporaire"})
        return calls

    def test_the_chain_is_four_native_steps_and_only_the_last_writes_out(self):
        calls = self.run_chain(4)
        self.assertEqual([a for a, _ in self.backend.calls], list(self.CHAIN))
        self.assertTrue(all(a.startswith("native:") for a, _ in self.backend.calls))
        self.assertEqual([p["OUTPUT"] for _, p in self.backend.calls], ["TEMPORARY_OUTPUT"] * 3 + [self.out])
        self.assertIsNone(calls[0][1])
        self.assertEqual(
            calls[0][0],
            {"layer_id": "out_1", "name": "14-network.prepare", "feature_count": 12, "crs": "EPSG:2154"},
        )

    def test_the_tolerance_is_read_in_meters_and_the_layer_snaps_against_itself(self):
        self.run_chain(0, tolerance={"value": 0.005, "unit": "km"})
        _, p = self.backend.calls[0]
        self.assertEqual(p["TOLERANCE"], 5.0)
        self.assertIs(p["INPUT"], p["REFERENCE_LAYER"])
        self.assertEqual(p["BEHAVIOR"], 4)  # extrémités seules, nœuds d'abord

    def test_the_split_crosses_the_snapped_layer_with_itself(self):
        self.run_chain(1)
        _, p = self.backend.calls[1]
        self.assertEqual((p["INPUT"].lid, p["LINES"].lid), ("temporaire", "temporaire"))

    def test_nulls_and_empties_are_removed_without_the_rejected_output(self):
        self.run_chain(2)
        algo, p = self.backend.calls[2]
        self.assertEqual((algo, p["REMOVE_EMPTY"]), ("native:removenullgeometries", True))
        self.assertNotIn("NULL_OUTPUT", p)

    def test_without_a_tolerance_the_extension_has_no_default(self):
        params = self.params()
        del params["tolerance"]
        _, calls = start(self.entry, self.backend, params)
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertEqual(self.backend.calls, [])

    def test_a_layer_in_degrees_goes_through_the_work_system_and_comes_back(self):
        calls = self.run_chain(6, layer_id="w", work_epsg=2154)
        names = [a for a, _ in self.backend.calls]
        self.assertEqual(
            names,
            ["native:reprojectlayer", self.CHAIN[0], self.CHAIN[1], self.CHAIN[2], "native:reprojectlayer", self.CHAIN[3]],
        )
        self.assertEqual(self.backend.calls[0][1]["TARGET_CRS"], "EPSG:2154")
        self.assertEqual(self.backend.calls[4][1]["TARGET_CRS"], "EPSG:4326")  # le système de la couche
        self.assertEqual(self.backend.calls[5][1]["OUTPUT"], self.out)
        self.assertIsNone(calls[0][1])

    def test_a_layer_in_meters_is_never_reprojected(self):
        self.run_chain(4)
        self.assertNotIn("native:reprojectlayer", [a for a, _ in self.backend.calls])

    def test_without_work_crs_a_layer_in_degrees_is_refused(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="w"))
        self.assertEqual(calls[0][1].code, "analysis.crs_not_metric")
        self.assertEqual(self.backend.calls, [])

    def test_polygons_points_and_unknown_layers_are_refused_before_any_launch(self):
        for layer in ("p", "g"):
            _, calls = start(self.entry, self.backend, self.params(layer_id=layer))
            self.assertEqual(calls[0][1].code, "analysis.bad_params")
        _, calls = start(self.entry, self.backend, self.params(layer_id="r"))
        self.assertEqual(calls[0][1].code, "layer.not_vector")
        _, calls = start(self.entry, self.backend, self.params(layer_id="nope"))
        self.assertEqual(calls[0][1].code, "layer.not_found")
        self.assertEqual(self.backend.calls, [])
        self.assertFalse(os.path.exists(self.out))

    def test_a_failure_leaves_no_file(self):
        _, calls = start(self.entry, self.backend, self.params())
        for _ in range(3):
            self.backend.finished(True, {"OUTPUT": "t"})
        self.assertTrue(os.path.exists(self.out))  # la dernière étape l'a écrit
        self.backend.finished(False, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assertFalse(os.path.exists(self.out))

    def test_the_chain_is_registered_cancellable_and_valid(self):
        self.assertEqual(self.entry["chain_version"], 1)
        self.assertEqual(analysis.validate_table(), [])
        self.assertTrue(analysis.derived_cancellable(analysis.ALGORITHMS)["network.prepare"])
        for algorithm in self.CHAIN + ("native:reprojectlayer",):
            self.assertIn(algorithm, analysis.CANCELLABLE_ALGORITHMS)
        self.assertEqual(set(analysis.required_algorithms(self.entry)), set(self.CHAIN) | {"native:reprojectlayer"})


class ZonalBackend(RasterBackend):
    """Doublure de `raster.zonal_statistics` : rasters lisibles (système, bandes), unité du fichier,
    statistiques lues sur la couche produite."""

    def __init__(self, sources, bands=None, unit=None, **kw):
        super().__init__(sources, **kw)
        self.bands, self.file_unit = bands or {}, unit
        self.stats, self.stats_call, self.unit_call = [], None, None

    load_output = FakeBackend.load_output  # ici la couche produite entre au projet

    def raster_band_count(self, layer):
        return self.bands.get(os.path.basename(layer.path), 1)

    def raster_unit(self, path):
        self.unit_call = path
        return self.file_unit

    def stats_of(self, layer, fields, label_field, limit):
        self.stats_call = (fields, label_field, limit)
        return self.stats[:limit], len(self.stats) > limit


class RasterZonalStatisticsTest(unittest.TestCase):
    """`raster.zonal_statistics` (epic 10, entrée 12) : entrée mixte, polygones par `layer_id` et raster par
    chemin, `native:zonalstatisticsfb` (qui écrit une nouvelle couche), résumé `mean`/`min`/`max` avec unité."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "3-raster.zonal_statistics.gpkg")
        self.entry = analysis.ALGORITHMS["raster.zonal_statistics"]
        self.raster = os.path.join(self.dir.name, "mnt.tif")
        for name in ("mnt.tif", "multi.tif", "sans-systeme.tif", "table.csv", "mnt.asc"):
            with open(os.path.join(self.dir.name, name), "wb") as f:
                f.write(b"x")
        self.backend = ZonalBackend(
            {"mnt.tif": "EPSG:2154", "multi.tif": "EPSG:2154", "sans-systeme.tif": None, "mnt.asc": "EPSG:2154"},
            bands={"multi.tif": 3},
            layers=[
                FakeLayer("z", name="communes", geometry="Polygon", fields=("nom", "pop")),
                FakeLayer("pts", name="gares", geometry="Point", fields=("nom",)),
                FakeLayer("wgs", name="communes-wgs", crs="EPSG:4326", geometry="Polygon", fields=("nom",)),
                FakeLayer("r", vector=False),
            ],
            loaded_count=2,
        )

    def tearDown(self):
        self.dir.cleanup()

    def path(self, name):
        return os.path.join(self.dir.name, name)

    def params(self, **extra):
        p = {"raster": self.raster, "layer_id": "z", "label_field": "nom", "out": self.out}
        p.update(extra)
        return p

    def stat(self, value, unit="m"):
        return {"value": value, "unit": unit}

    def test_native_algorithm_writes_a_new_layer_with_three_statistics(self):
        self.backend.stats = [
            ("Nord", {"mean": 95.5, "min": 80.0, "max": 120.0}),
            ("Sud", {"mean": 82.25, "min": 78.0, "max": 90.0}),
        ]
        _, calls = start(self.entry, self.backend, self.params())
        algo, p = self.backend.calls[0]
        self.assertEqual(algo, "native:zonalstatisticsfb")  # jamais `qgis:zonalstatistics`, qui écrit dans l'entrée
        self.assertEqual(p["INPUT"].lid, "z")
        self.assertEqual((p["INPUT_RASTER"], p["RASTER_BAND"]), (self.raster, 1))
        self.assertEqual(p["STATISTICS"], [2, 5, 6])  # moyenne, minimum, maximum
        self.assertEqual(p["OUTPUT"], self.out)
        self.backend.finished(True, {})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual((result["feature_count"], result["crs"], result["truncated"]), (2, "EPSG:2154", False))
        self.assertEqual(
            result["rows"][0],
            {"label": "Nord", "values": {"mean": self.stat(95.5), "min": self.stat(80.0), "max": self.stat(120.0)}},
        )
        fields, label_field, limit = self.backend.stats_call
        self.assertEqual((label_field, limit), ("nom", 100))
        self.assertEqual(fields, [("mean", "_mean"), ("min", "_min"), ("max", "_max")])

    def test_unit_is_declared_then_read_from_the_file_then_the_metre(self):
        self.backend.stats = [("A", {"mean": 5.0, "min": 1.0, "max": 9.0})]
        for params, file_unit, expected in (
            ({"unit": "°"}, "metre", "°"),
            ({}, "degrees", "°"),
            ({}, "metre", "m"),
            ({}, None, "m"),
            ({}, "", "m"),
            ({}, "feet", "feet"),
        ):
            self.backend.file_unit = file_unit
            self.backend.calls.clear()
            _, calls = start(self.entry, self.backend, self.params(**params))
            self.backend.finished(True, {})
            self.assertEqual({v["unit"] for v in calls[-1][0]["rows"][0]["values"].values()}, {expected}, params)

    def test_a_polygon_outside_the_raster_is_a_row_without_value(self):
        self.backend.stats = [("Loin", {"mean": None, "min": None, "max": None}), ("A", {"mean": 1.0, "min": 1.0, "max": 1.0})]
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {})
        rows = calls[0][0]["rows"]
        self.assertEqual(rows[0], {"label": "Loin", "values": {}})
        self.assertEqual(set(rows[1]["values"]), {"mean", "min", "max"})

    def test_more_than_100_zones_are_truncated(self):
        self.backend.stats = [(str(i), {"mean": 1.0, "min": 1.0, "max": 1.0}) for i in range(150)]
        self.backend.loaded_count = 150
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {})
        result = calls[0][0]
        self.assertEqual((len(result["rows"]), result["truncated"], result["feature_count"]), (100, True, 150))

    def test_label_field_is_optional_and_checked(self):
        p = self.params()
        del p["label_field"]
        _, calls = start(self.entry, self.backend, p)
        self.backend.finished(True, {})
        self.assertIsNone(calls[0][1])
        self.assertIsNone(self.backend.stats_call[1])
        _, calls = start(self.entry, self.backend, self.params(label_field="absent"))
        self.assertEqual(calls[0][1].code, "analysis.unknown_field")

    def test_a_layer_that_is_not_made_of_polygons_is_refused_before_any_run(self):
        _, calls = start(self.entry, self.backend, self.params(layer_id="pts"))
        self.assertEqual(calls[0][1].code, "analysis.bad_params")
        self.assertEqual(self.backend.calls, [])
        self.assertFalse(os.path.exists(self.out))

    def test_unknown_or_raster_layers_are_refused(self):
        for layer_id, code in (("nope", "layer.not_found"), ("r", "layer.not_vector")):
            _, calls = start(self.entry, self.backend, self.params(layer_id=layer_id))
            self.assertEqual(calls[0][1].code, code)
        self.assertEqual(self.backend.calls, [])

    def test_a_missing_or_unreadable_raster_is_refused(self):
        for raster, code in (
            (self.path("absent.tif"), "layer.not_found"),
            (None, "layer.not_found"),
            (self.path("table.csv"), "layer.invalid_source"),  # pas un GeoTIFF
            (self.path("mnt.asc"), "layer.invalid_source"),  # lisible par QGIS mais pas un .tif
        ):
            _, calls = start(self.entry, self.backend, self.params(raster=raster))
            self.assertEqual(calls[0][1].code, code, raster)
        self.assertEqual(self.backend.calls, [])
        self.assertFalse(os.path.exists(self.out))

    def test_several_bands_or_no_system_are_refused(self):
        for name in ("multi.tif", "sans-systeme.tif"):
            _, calls = start(self.entry, self.backend, self.params(raster=self.path(name)))
            self.assertEqual(calls[0][1].code, "analysis.bad_params", name)
        self.assertEqual(self.backend.calls, [])

    def test_a_layer_in_another_system_is_accepted_qgis_reprojects_it(self):
        self.backend.stats = [("A", {"mean": 95.0, "min": 90.5, "max": 99.5})]
        _, calls = start(self.entry, self.backend, self.params(layer_id="wgs"))
        self.assertEqual(len(self.backend.calls), 1)
        self.backend.finished(True, {})
        self.assertIsNone(calls[0][1])

    def test_the_raster_file_is_never_touched(self):
        before = open(self.raster, "rb").read()
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {})
        self.assertEqual(open(self.raster, "rb").read(), before)
        self.assertEqual(sorted(os.listdir(self.dir.name)).count("mnt.tif.aux.xml"), 0)

    def test_a_failed_algorithm_leaves_no_file(self):
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(False, {})
        self.assertEqual(calls[0][1].code, "analysis.failed")
        self.assertFalse(os.path.exists(self.out))

    def test_cancellation_leaves_no_file(self):
        g, calls = start(self.entry, self.backend, self.params())
        g.cancel()
        self.backend.finished(False, {})
        self.assertEqual(calls[0][1].code, "qgis.cancelled")
        self.assertFalse(os.path.exists(self.out))

    def test_the_row_is_cancellable_and_the_chain_is_one_algorithm(self):
        self.assertTrue(analysis.derived_cancellable({"raster.zonal_statistics": self.entry})["raster.zonal_statistics"])
        self.assertEqual(analysis.validate_table({"raster.zonal_statistics": self.entry}), [])
        self.assertEqual(analysis.required_algorithms(self.entry), ["native:zonalstatisticsfb"])

    def test_gdal_pam_is_held_for_the_gesture_and_given_back(self):
        taken, given = [], []
        original = analysis._pam_off, analysis._pam_restore
        analysis._pam_off = lambda: taken.append(1) or True
        analysis._pam_restore = lambda: given.append(1)
        try:
            _, calls = start(self.entry, self.backend, self.params())
            self.assertEqual((len(taken), len(given)), (1, 0))  # tenu pendant l'algorithme
            self.backend.finished(True, {})
            self.assertEqual((len(taken), len(given)), (1, 1))
            _, calls = start(self.entry, self.backend, self.params(layer_id="pts"))  # refus : rendu aussi
            self.assertEqual(len(given), 1 + (len(taken) - 1))
        finally:
            analysis._pam_off, analysis._pam_restore = original


class ContourTest(unittest.TestCase):
    """`raster.contour` (epic 10, entrée 26) : entrée raster par chemin, sortie en couche de lignes,
    `gdal:contour`, équidistance verticale en mètres, champ `elevation`."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "1-raster.contour.gpkg")
        self.entry = analysis.ALGORITHMS["raster.contour"]
        self.raster = os.path.join(self.dir.name, "mnt.tif")
        for name in ("mnt.tif", "multi.tif", "sans-systeme.tif", "mnt.asc"):
            with open(os.path.join(self.dir.name, name), "wb") as f:
                f.write(b"x")
        self.originals = {n: self.read(n) for n in os.listdir(self.dir.name)}
        self.backend = ZonalBackend(
            {"mnt.tif": "EPSG:2154", "multi.tif": "EPSG:2154", "sans-systeme.tif": None, "mnt.asc": "EPSG:2154"},
            bands={"multi.tif": 3},
            loaded_count=11,
        )

    def tearDown(self):
        self.dir.cleanup()

    def read(self, name):
        with open(os.path.join(self.dir.name, name), "rb") as f:
            return f.read()

    def path(self, name):
        return os.path.join(self.dir.name, name)

    def params(self, **extra):
        p = {"raster": self.raster, "interval": {"value": 5, "unit": "m"}, "out": self.out}
        p.update(extra)
        return p

    def test_the_row_is_gdal_contour_with_the_elevation_field(self):
        self.assertEqual(self.entry["algorithm"], "gdal:contour")
        self.assertEqual(analysis.required_algorithms(self.entry), ["gdal:contour"])
        _, calls = start(self.entry, self.backend, self.params())
        algo, p = self.backend.calls[0]
        self.assertEqual(algo, "gdal:contour")
        self.assertEqual((p["INPUT"], p["BAND"], p["INTERVAL"]), (self.raster, 1, 5.0))
        self.assertEqual(p["FIELD_NAME"], "elevation")
        self.assertEqual(p["OUTPUT"], self.out)
        self.backend.finished(True, {})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(
            result, {"layer_id": "out_1", "name": "1-raster.contour", "feature_count": 11, "crs": "EPSG:2154"}
        )
        self.assertEqual(self.backend.loaded, self.out)  # la couche produite entre au projet

    def test_kilometres_are_converted_to_metres(self):
        for interval, expected in (({"value": 0.005, "unit": "km"}, 5.0), ({"value": 12.5, "unit": "m"}, 12.5)):
            self.backend.calls.clear()
            start(self.entry, self.backend, self.params(interval=interval))
            self.assertEqual(self.backend.calls[0][1]["INTERVAL"], expected)

    def test_a_bad_interval_is_refused_before_any_launch(self):
        for interval in ({"value": 0, "unit": "m"}, {"value": -5, "unit": "m"}, {"value": 5, "unit": "ft"}, 5, None):
            backend = ZonalBackend({"mnt.tif": "EPSG:2154"})
            _, calls = start(self.entry, backend, self.params(interval=interval))
            self.assertEqual(backend.calls, [])
            self.assertEqual(calls[0][0], None)
            self.assertEqual(calls[0][1].code, analysis.BAD_PARAMS)
            self.assertFalse(os.path.exists(self.out))

    def test_unreadable_rasters_are_refused_with_the_existing_codes(self):
        cases = (
            (self.path("absent.tif"), analysis.NOT_FOUND),
            (self.path("mnt.asc"), analysis.INVALID_SOURCE),
            (self.path("multi.tif"), analysis.BAD_PARAMS),
            (self.path("sans-systeme.tif"), analysis.BAD_PARAMS),
        )
        for raster, code in cases:
            backend = ZonalBackend(self.backend.sources, bands={"multi.tif": 3})
            _, calls = start(self.entry, backend, self.params(raster=raster))
            self.assertEqual(backend.calls, [], raster)
            self.assertEqual(calls[0][1].code, code, raster)
        self.assertEqual({n: self.read(n) for n in os.listdir(self.dir.name)}, self.originals)

    def test_a_failure_leaves_no_partial_file_and_the_source_intact(self):
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(False, {})
        self.assertEqual(calls[0][1].code, analysis.FAILED)
        self.assertFalse(os.path.exists(self.out))
        self.assertEqual({n: self.read(n) for n in os.listdir(self.dir.name) if n in self.originals}, self.originals)

    def test_a_missing_algorithm_is_not_announced(self):
        backend = FakeBackend()
        self.assertIn("raster.contour", analysis.available_chains(analysis.ALGORITHMS, backend))
        backend.missing_algorithms = {"gdal:contour"}
        self.assertNotIn("raster.contour", analysis.available_chains(analysis.ALGORITHMS, backend))

    def test_the_command_can_be_cancelled(self):
        self.assertTrue(analysis.derived_cancellable(analysis.ALGORITHMS)["raster.contour"])


class AlignTest(unittest.TestCase):
    """`raster.align` (epic 10, ticket 38) : deux rasters en entrée, `native:alignsingleraster` avec l'emprise
    de la référence, sortie GeoTIFF, résultat `file` seul."""

    SOURCES = {"classes.tif": "EPSG:2154", "mnt.tif": "EPSG:2154", "mnt-3857.tif": "EPSG:3857",
               "multi.tif": "EPSG:2154", "sans-systeme.tif": None, "classes.asc": "EPSG:2154"}

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "1-raster.align.tif")
        self.entry = analysis.ALGORITHMS["raster.align"]
        for name in self.SOURCES:
            with open(os.path.join(self.dir.name, name), "wb") as f:
                f.write(b"II*" + name.encode())
        self.originals = {n: self.read(n) for n in self.SOURCES}

    def tearDown(self):
        self.dir.cleanup()

    def read(self, name):
        with open(os.path.join(self.dir.name, name), "rb") as f:
            return f.read()

    def path(self, name):
        return os.path.join(self.dir.name, name)

    def backend(self, **kw):
        return ZonalBackend(self.SOURCES, bands={"multi.tif": 3}, **kw)

    def params(self, **extra):
        p = {"raster": self.path("classes.tif"), "reference": self.path("mnt.tif"), "out": self.out}
        p.update(extra)
        return p

    def assert_no_output(self):
        self.assertEqual([n for n in os.listdir(self.dir.name) if n.startswith("1-raster.align")], [])

    def test_the_row_is_the_single_raster_alignment_on_the_reference_extent(self):
        self.assertEqual(self.entry["algorithm"], "native:alignsingleraster")
        self.assertEqual(analysis.required_algorithms(self.entry), ["native:alignsingleraster"])
        b = self.backend()
        _, calls = start(self.entry, b, self.params())
        algorithm, p = b.calls[0]
        self.assertEqual(algorithm, "native:alignsingleraster")
        self.assertEqual(p["INPUT"], self.path("classes.tif"))
        self.assertEqual(p["REFERENCE_LAYER"], self.path("mnt.tif"))
        self.assertEqual(p["OUTPUT"], self.out)
        self.assertFalse(p["RESCALE"])
        self.assertEqual(p["RESAMPLING_METHOD"], 0)  # `nearest` par défaut
        # L'emprise de la référence, lue à part et dans son système ; jamais celle de la source.
        self.assertEqual(p["EXTENT"], "100.0,300.0,200.0,400.0 [EPSG:2154]")
        self.assertEqual(b.extent_of, [self.path("mnt.tif")])
        b.finished(True, {"OUTPUT": self.out})
        # Résultat `file` seul (fiche du catalogue) ; le GeoTIFF n'entre pas au projet.
        self.assertEqual(calls, [({"file": self.out}, None)])
        self.assertEqual(b.added, [])

    def test_the_resampling_is_nearest_or_bilinear_only(self):
        for name, index in (("nearest", 0), ("bilinear", 1)):
            b = self.backend()
            start(self.entry, b, self.params(resampling=name))
            self.assertEqual(b.calls[0][1]["RESAMPLING_METHOD"], index, name)
        b = self.backend()
        _, calls = start(self.entry, b, self.params(resampling="cubic"))
        self.assertEqual(calls[0][1].code, analysis.BAD_PARAMS)
        self.assertEqual(b.calls, [])

    def test_a_reference_in_another_system_is_admitted(self):
        b = self.backend()
        _, calls = start(self.entry, b, self.params(reference=self.path("mnt-3857.tif")))
        self.assertEqual(len(b.calls), 1)
        self.assertTrue(b.calls[0][1]["EXTENT"].endswith("[EPSG:3857]"))
        b.finished(True, {})
        self.assertEqual(calls[0][0], {"file": self.out})

    def test_either_raster_unreadable_is_refused_before_any_launch(self):
        cases = (
            ("raster", "absent.tif", analysis.NOT_FOUND),
            ("reference", "absent.tif", analysis.NOT_FOUND),
            ("raster", "classes.asc", analysis.INVALID_SOURCE),
            ("reference", "classes.asc", analysis.INVALID_SOURCE),
            ("raster", "multi.tif", analysis.BAD_PARAMS),
            ("reference", "multi.tif", analysis.BAD_PARAMS),
            ("raster", "sans-systeme.tif", analysis.BAD_PARAMS),
            ("reference", "sans-systeme.tif", analysis.BAD_PARAMS),
        )
        for key, name, code in cases:
            b = self.backend()
            _, calls = start(self.entry, b, self.params(**{key: self.path(name)}))
            self.assertEqual(b.calls, [], (key, name))
            self.assertEqual(calls[0][1].code, code, (key, name))
            self.assertNotIn(self.dir.name, calls[0][1].message)
            self.assert_no_output()
        self.assertEqual({n: self.read(n) for n in self.SOURCES}, self.originals)

    def test_a_failure_leaves_no_partial_file_and_the_originals_intact(self):
        # Emprises sans recouvrement : QGIS échoue, le message du noyau est `analysis.failed`.
        b = self.backend()
        _, calls = start(self.entry, b, self.params())
        with open(self.out, "wb") as f:
            f.write(b"partiel")
        b.finished(False, {})
        self.assertEqual(calls[0][1].code, analysis.FAILED)
        self.assert_no_output()
        self.assertEqual({n: self.read(n) for n in self.SOURCES}, self.originals)

    def test_an_unreadable_output_is_a_failure_and_is_removed(self):
        b = self.backend(written_readable=False)
        _, calls = start(self.entry, b, self.params())
        b.finished(True, {})
        self.assertEqual(calls[0][1].code, analysis.FAILED)
        self.assert_no_output()

    def test_a_missing_algorithm_is_not_announced(self):
        backend = FakeBackend()
        self.assertIn("raster.align", analysis.available_chains(analysis.ALGORITHMS, backend))
        backend.missing_algorithms = {"native:alignsingleraster"}
        self.assertNotIn("raster.align", analysis.available_chains(analysis.ALGORITHMS, backend))

    def test_the_command_can_be_cancelled(self):
        self.assertTrue(analysis.derived_cancellable(analysis.ALGORITHMS)["raster.align"])
        b = self.backend()
        g, calls = start(self.entry, b, self.params())
        g.cancel()
        self.assertTrue(b.handle.cancelled)
        b.finished(False, {})
        self.assertEqual(calls[0][1].code, "qgis.cancelled")
        self.assert_no_output()


class PolygonizeTest(unittest.TestCase):
    """`raster.polygonize` (epic 10, ticket 37) : entrée raster par chemin, sortie en couche de polygones,
    `gdal:polygonize`, bande au choix, champ `value`, quatre voisins."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "1-raster.polygonize.gpkg")
        self.entry = analysis.ALGORITHMS["raster.polygonize"]
        self.raster = os.path.join(self.dir.name, "classes.tif")
        for name in ("classes.tif", "multi.tif", "sans-systeme.tif", "classes.asc"):
            with open(os.path.join(self.dir.name, name), "wb") as f:
                f.write(b"x")
        self.originals = {n: self.read(n) for n in os.listdir(self.dir.name)}
        self.sources = {
            "classes.tif": "EPSG:2154", "multi.tif": "EPSG:2154", "sans-systeme.tif": None, "classes.asc": "EPSG:2154",
        }
        self.backend = ZonalBackend(self.sources, bands={"multi.tif": 3}, loaded_count=4)

    def tearDown(self):
        self.dir.cleanup()

    def read(self, name):
        with open(os.path.join(self.dir.name, name), "rb") as f:
            return f.read()

    def path(self, name):
        return os.path.join(self.dir.name, name)

    def params(self, **extra):
        p = {"raster": self.raster, "out": self.out}
        p.update(extra)
        return p

    def test_the_row_is_gdal_polygonize_with_the_value_field_and_four_neighbours(self):
        self.assertEqual(self.entry["algorithm"] if "algorithm" in self.entry else self.entry["chain"][0]["algorithm"],
                         "gdal:polygonize")
        self.assertEqual(analysis.required_algorithms(self.entry), ["gdal:polygonize"])
        _, calls = start(self.entry, self.backend, self.params())
        algo, p = self.backend.calls[0]
        self.assertEqual(algo, "gdal:polygonize")
        self.assertEqual((p["INPUT"], p["BAND"], p["FIELD"]), (self.raster, 1, "value"))
        self.assertIs(p["EIGHT_CONNECTEDNESS"], False)
        self.assertEqual(p["OUTPUT"], self.out)
        self.backend.finished(True, {})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(
            result, {"layer_id": "out_1", "name": "1-raster.polygonize", "feature_count": 4, "crs": "EPSG:2154"}
        )
        self.assertEqual(self.backend.loaded, self.out)

    def test_a_chosen_band_is_passed_on_in_a_multiband_raster(self):
        _, calls = start(self.entry, self.backend, self.params(raster=self.path("multi.tif"), band=2))
        self.assertEqual(self.backend.calls[0][1]["BAND"], 2)
        self.backend.finished(True, {})
        self.assertIsNone(calls[0][1])

    def test_a_multiband_raster_without_band_uses_the_first(self):
        start(self.entry, self.backend, self.params(raster=self.path("multi.tif")))
        self.assertEqual(self.backend.calls[0][1]["BAND"], 1)

    def test_a_missing_band_is_refused_before_any_launch(self):
        for band in (4, 99):
            backend = ZonalBackend(self.sources, bands={"multi.tif": 3})
            _, calls = start(self.entry, backend, self.params(raster=self.path("multi.tif"), band=band))
            self.assertEqual(backend.calls, [])
            self.assertEqual(calls[0][1].code, analysis.BAD_PARAMS)
            self.assertFalse(os.path.exists(self.out))
        backend = ZonalBackend(self.sources)
        _, calls = start(self.entry, backend, self.params(band=2))  # raster à une bande
        self.assertEqual((backend.calls, calls[0][1].code), ([], analysis.BAD_PARAMS))

    def test_an_invalid_band_is_refused_before_any_launch(self):
        for band in (0, -1, "2", 1.5, True):
            backend = ZonalBackend(self.sources, bands={"multi.tif": 3})
            _, calls = start(self.entry, backend, self.params(raster=self.path("multi.tif"), band=band))
            self.assertEqual(backend.calls, [], band)
            self.assertEqual(calls[0][1].code, analysis.BAD_PARAMS, band)

    def test_unreadable_rasters_are_refused_with_the_existing_codes(self):
        cases = (
            (self.path("absent.tif"), analysis.NOT_FOUND),
            (self.path("classes.asc"), analysis.INVALID_SOURCE),
            (self.path("sans-systeme.tif"), analysis.BAD_PARAMS),
        )
        for raster, code in cases:
            backend = ZonalBackend(self.sources, bands={"multi.tif": 3})
            _, calls = start(self.entry, backend, self.params(raster=raster))
            self.assertEqual(backend.calls, [], raster)
            self.assertEqual(calls[0][1].code, code, raster)
        self.assertEqual({n: self.read(n) for n in os.listdir(self.dir.name)}, self.originals)

    def test_a_failure_leaves_no_partial_file_and_the_source_intact(self):
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(False, {})
        self.assertEqual(calls[0][1].code, analysis.FAILED)
        self.assertFalse(os.path.exists(self.out))
        self.assertEqual({n: self.read(n) for n in os.listdir(self.dir.name) if n in self.originals}, self.originals)

    def test_a_missing_algorithm_is_not_announced(self):
        backend = FakeBackend()
        self.assertIn("raster.polygonize", analysis.available_chains(analysis.ALGORITHMS, backend))
        backend.missing_algorithms = {"gdal:polygonize"}
        self.assertNotIn("raster.polygonize", analysis.available_chains(analysis.ALGORITHMS, backend))

    def test_the_command_can_be_cancelled(self):
        self.assertTrue(analysis.derived_cancellable(analysis.ALGORITHMS)["raster.polygonize"])

    def test_raster_contour_still_refuses_a_multiband_raster(self):
        contour = analysis.ALGORITHMS["raster.contour"]
        backend = ZonalBackend(self.sources, bands={"multi.tif": 3})
        _, calls = start(contour, backend, {"raster": self.path("multi.tif"),
                                            "interval": {"value": 5, "unit": "m"}, "out": self.out})
        self.assertEqual((backend.calls, calls[0][1].code), ([], analysis.BAD_PARAMS))


class AtlasTest(unittest.TestCase):
    """`layout.export_atlas` : genre `layout` de la table fermée (AD-24), `native:atlaslayouttopdf`
    sur une mise en page montée le temps de l'appel."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.out = os.path.join(self.dir.name, "1-layout.export_atlas.pdf")
        self.entry = analysis.ALGORITHMS["layout.export_atlas"]
        self.backend = FakeBackend(
            [FakeLayer("zones", name="zones", fields=("nom", "code"), count=3), FakeLayer("vide", count=0),
             FakeLayer("r", vector=False)]
        )

    def tearDown(self):
        self.dir.cleanup()

    def params(self, **extra):
        p = {"title": "Atlas des zones", "coverage_layer_id": "zones", "out": self.out}
        p.update(extra)
        return p

    def test_three_features_make_three_pages_at_the_core_path(self):
        g, calls = start(self.entry, self.backend, self.params())
        algo, p = self.backend.calls[0]
        self.assertEqual(algo, "native:atlaslayouttopdf")
        self.assertEqual(p["COVERAGE_LAYER"].lid, "zones")
        self.assertEqual(p["LAYOUT"], "cassini-atlas-test")
        self.assertEqual([layer.lid for layer in p["LAYERS"]], ["fond", "gares"])  # locales seules
        self.assertEqual(p["OUTPUT"], self.out)  # exactement le chemin dicté par le noyau
        self.assertEqual(calls, [])
        mounted = self.backend.mounts[0]
        self.assertEqual((mounted.title, mounted.label_field), ("Atlas des zones", None))
        self.assertEqual(mounted.removed, 0)  # montée jusqu'à la fin du calcul
        self.backend.finished(True, {})
        result, error = calls[0]
        self.assertIsNone(error)
        self.assertEqual(
            result,
            {"file": self.out, "page_count": 3, "layer_count": 2, "skipped_layers": ["Fond OSM"],
             "sources": ["fond.gpkg", "gares.gpkg"], "truncated": False},
        )
        self.assertEqual(mounted.removed, 1)
        self.assertTrue(os.path.exists(self.out))

    def test_no_filter_or_sort_expression_is_ever_emitted(self):
        start(self.entry, self.backend, self.params(label_field="nom"))
        self.assertEqual(set(self.backend.calls[0][1]), {"COVERAGE_LAYER", "LAYOUT", "LAYERS", "OUTPUT"})

    def test_the_label_field_is_checked_then_given_to_the_mounting(self):
        start(self.entry, self.backend, self.params(label_field="nom"))
        self.assertEqual(self.backend.mounts[0].label_field, "nom")

    def test_an_unknown_label_field_is_refused_before_any_launch(self):
        _, calls = start(self.entry, self.backend, self.params(label_field="zzz"))
        self.assertEqual(calls[0][1].code, "analysis.unknown_field")
        self.assertEqual((self.backend.calls, self.backend.mounts), ([], []))
        self.assertFalse(os.path.exists(self.out))

    def test_an_expression_is_not_a_label_field(self):
        _, calls = start(self.entry, self.backend, self.params(label_field="\"nom\" || 'x'"))
        self.assertEqual(calls[0][1].code, "analysis.unknown_field")
        self.assertEqual(self.backend.mounts, [])

    def test_an_empty_coverage_is_refused_without_file(self):
        _, calls = start(self.entry, self.backend, self.params(coverage_layer_id="vide"))
        self.assertEqual(calls[0][1].code, "layer.empty")
        self.assertEqual((self.backend.calls, self.backend.mounts), ([], []))
        self.assertFalse(os.path.exists(self.out))

    def test_a_missing_or_raster_coverage_is_refused(self):
        _, calls = start(self.entry, self.backend, self.params(coverage_layer_id="nope"))
        self.assertEqual(calls[0][1].code, "layer.not_found")
        _, calls = start(self.entry, self.backend, self.params(coverage_layer_id="r"))
        self.assertEqual(calls[0][1].code, "layer.not_vector")
        self.assertEqual(self.backend.mounts, [])

    def test_a_blank_title_is_refused(self):
        for title in ("", "   ", None, 3):
            _, calls = start(self.entry, self.backend, self.params(title=title))
            self.assertEqual(calls[0][1].code, "layout.bad_params", title)
        self.assertEqual(self.backend.mounts, [])

    def test_only_remote_layers_is_refused_without_file(self):
        self.backend.mount_error = gestures.GestureError("layout.empty", "Aucune couche locale visible.")
        _, calls = start(self.entry, self.backend, self.params())
        self.assertEqual(calls[0][1].code, "layout.empty")
        self.assertEqual(self.backend.calls, [])
        self.assertFalse(os.path.exists(self.out))

    def test_a_failing_algorithm_removes_the_file_and_the_layout(self):
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(False, {})
        self.assertEqual(calls[0][1].code, "layout.export_failed")
        self.assertFalse(os.path.exists(self.out))
        self.assertEqual(self.backend.mounts[0].removed, 1)

    def test_an_empty_file_is_a_failure(self):
        self.backend.write = False
        _, calls = start(self.entry, self.backend, self.params())
        self.backend.finished(True, {})
        self.assertEqual(calls[0][1].code, "layout.export_failed")
        self.assertEqual(self.backend.mounts[0].removed, 1)

    def test_a_cancel_removes_the_layout_and_the_file(self):
        g, calls = start(self.entry, self.backend, self.params())
        g.cancel()
        self.backend.finished(False, {})
        self.assertEqual(calls[0][1].code, "qgis.cancelled")
        self.assertEqual(self.backend.mounts[0].removed, 1)
        self.assertFalse(os.path.exists(self.out))

    def test_the_row_is_valid_not_cancellable_and_never_touches_the_network(self):
        self.assertEqual(analysis.validate_table({"layout.export_atlas": self.entry}), [])
        self.assertFalse(analysis.derived_cancellable(analysis.ALGORITHMS)["layout.export_atlas"])
        self.assertEqual(analysis.required_algorithms(self.entry), ["native:atlaslayouttopdf"])
        self.assertIn("layout.export_atlas", analysis.available_chains(analysis.ALGORITHMS, self.backend))
        self.backend.missing_algorithms = {"native:atlaslayouttopdf"}
        self.assertNotIn("layout.export_atlas", analysis.available_chains(analysis.ALGORITHMS, self.backend))


class FormHidesCoreFilledTest(unittest.TestCase):
    def test_out_is_not_a_form_field(self):
        schema = {
            "type": "object",
            "properties": {"out": {"type": "string"}, "layer_id": {"type": "string"}},
            "required": ["layer_id"],
        }
        self.assertEqual([f.name for f in form.build_fields(schema)], ["layer_id"])


class ResultFieldsTest(unittest.TestCase):
    """`fixtures/result-fields.json`, lu aussi par le noyau (`core/src/style/layer.rs`) : les
    champs de mesure que le noyau dégrade par défaut sont ceux qu'écrit l'extension (bogue 13)."""

    def test_the_shared_measure_fields_are_the_fields_written_here(self):
        path = os.path.join(HERE, "..", "..", "fixtures", "result-fields.json")
        with open(path, encoding="utf-8") as f:
            fields = json.load(f)["fields"]
        self.assertEqual(fields["count_points_in_polygon"], analysis._COUNT_FIELD)
        self.assertEqual(fields["count_points_in_polygon_weighted"], analysis._WEIGHT_RESULT_FIELD)
        self.assertEqual(fields["sum_line_lengths"], analysis._LENGTH_FIELD)
        self.assertEqual(fields["zonal_statistics_mean"], analysis._ZONAL_PREFIX + "mean")
        self.assertIn("mean", [name for name, _ in analysis._ZONAL_STATISTICS])
        self.assertEqual(
            fields["area"], {unit: analysis._area_field({"unit": unit}) for unit in analysis._AREA_UNITS}
        )


if __name__ == "__main__":
    unittest.main()

"""Tests sans QGIS des phrases du journal explicite : ce que chaque étape a fait."""

import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "cassini_qgis"))

import summary  # noqa: E402
import texts  # noqa: E402

NAMES = {"gares_1": "Gares", "parcelles_2": "Parcelles", "tampon_3": "Tampon", "prix_4": "Prix"}


def qgis_name(layer_id):
    return NAMES.get(layer_id)


def say(command, params, result=None, lang="fr", step_names=None, catalogue=None):
    return summary.sentence(command, params, result, lang, qgis_name, step_names, catalogue)


BUFFER = {"layer_id": "gares_1", "distance": {"value": 500, "unit": "m"}}
BUFFER_OUT = {"layer_id": "tampon_3", "name": "Tampon", "feature_count": 8, "crs": "EPSG:2154"}


class LayerCommandsTest(unittest.TestCase):
    def test_buffer_matches_the_demo_sentence(self):
        self.assertEqual(
            say("analysis.buffer", BUFFER, BUFFER_OUT),
            "Zone tampon de 500 m autour de Gares : nouvelle couche Tampon, 8 entités.",
        )
        self.assertEqual(
            say("analysis.buffer", BUFFER, BUFFER_OUT, lang="en"),
            "Buffer of 500 m around Gares: new layer Tampon, 8 features.",
        )

    def test_a_created_layer_is_cited_by_its_live_name(self):
        # Bogue 12 : la couche posée porte le nom lisible du noyau ; le résultat garde le radical.
        names = {"gares_1": "Gares", "out_5": "Zones à moins de 500 m de Gares (étape 5)"}
        out = {"layer_id": "out_5", "name": "5-analysis.buffer", "feature_count": 8, "crs": "EPSG:2154"}
        text = summary.sentence("analysis.buffer", BUFFER, out, "fr", names.get)
        self.assertEqual(
            text,
            "Zone tampon de 500 m autour de Gares : nouvelle couche "
            "Zones à moins de 500 m de Gares (étape 5), 8 entités.",
        )
        # Couche disparue du projet, ou sans nom vivant : repli sur le radical.
        text = summary.sentence("analysis.buffer", BUFFER, out, "fr", {"gares_1": "Gares"}.get)
        self.assertIn("nouvelle couche 5-analysis.buffer, 8 entités", text)
        # Une étape suivante cite la sortie d'un plan par son nom vivant.
        label = summary.label(
            "analysis.buffer",
            {"layer_id": "step:5", "distance": {"value": 1, "unit": "km"}},
            "fr",
            names.get,
            {5: out},
        )
        self.assertIn("Zones à moins de 500 m de Gares (étape 5)", label)

    def test_a_buffer_computed_in_another_system_says_so(self):
        # Les gares sont en degrés : le noyau a fait calculer le tampon en Lambert-93 (9.16) et
        # l'a journalisé sous `work_epsg`.
        computed = dict(BUFFER, work_epsg=2154)
        self.assertEqual(
            say("analysis.buffer", computed, BUFFER_OUT),
            "Zone tampon de 500 m autour de Gares, calculée en EPSG:2154 : nouvelle couche Tampon, 8 entités.",
        )
        self.assertEqual(
            say("analysis.buffer", computed, BUFFER_OUT, lang="en"),
            "Buffer of 500 m around Gares, computed in EPSG:2154: new layer Tampon, 8 features.",
        )
        # Sans `work_epsg` (couche en mètres), avec une valeur illisible, ou sans résultat : rien.
        for params in (BUFFER, dict(BUFFER, work_epsg="2154"), dict(BUFFER, work_epsg=True)):
            self.assertEqual(
                say("analysis.buffer", params, BUFFER_OUT),
                "Zone tampon de 500 m autour de Gares : nouvelle couche Tampon, 8 entités.",
            )
        self.assertEqual(say("analysis.buffer", computed), "Zone tampon de 500 m autour de Gares.")

    def test_the_detail_of_a_done_buffer_forwards_the_logged_work_crs(self):
        class Item:
            command = "analysis.buffer"
            params = dict(BUFFER, work_epsg=32632)
            result = BUFFER_OUT
            status = summary.runlog.DONE

        text = summary.detail(Item(), "Tampon", "fr", qgis_name)
        self.assertIn(", calculée en EPSG:32632 :", text)

    def test_singular_and_plural(self):
        one = dict(BUFFER_OUT, feature_count=1)
        zero = dict(BUFFER_OUT, feature_count=0)
        self.assertTrue(say("analysis.buffer", BUFFER, one).endswith("1 entité."))
        self.assertTrue(say("analysis.buffer", BUFFER, zero).endswith("0 entité."))
        self.assertTrue(say("analysis.buffer", BUFFER, one, lang="en").endswith("1 feature."))
        self.assertTrue(say("analysis.buffer", BUFFER, zero, lang="en").endswith("0 features."))

    def test_decimal_distance_and_dissolve(self):
        params = {"layer_id": "gares_1", "distance": {"value": 0.5, "unit": "km"}, "dissolve": True}
        self.assertEqual(say("analysis.buffer", params), "Zone tampon de 0,5 km autour de Gares, fusionnée.")
        self.assertEqual(say("analysis.buffer", params, lang="en"), "Buffer of 0.5 km around Gares, dissolved.")

    def test_without_result_only_parameters(self):
        self.assertEqual(say("analysis.buffer", BUFFER), "Zone tampon de 500 m autour de Gares.")
        self.assertEqual(say("analysis.buffer", BUFFER, "illisible"), "Zone tampon de 500 m autour de Gares.")
        self.assertEqual(
            say("analysis.buffer", BUFFER, {"name": "Tampon"}), "Zone tampon de 500 m autour de Gares."
        )

    def test_intersect(self):
        params = {"layer_id": "parcelles_2", "overlay_layer_id": "tampon_3"}
        out = {"layer_id": "x_4", "name": "Parcelles retenues", "feature_count": 42}
        self.assertEqual(
            say("analysis.intersect", params, out),
            "Intersection de Parcelles avec Tampon : nouvelle couche Parcelles retenues, 42 entités.",
        )

    def test_difference(self):
        params = {"layer_id": "parcelles_2", "overlay_layer_id": "tampon_3"}
        out = {"layer_id": "x_4", "name": "Parcelles hors zone", "feature_count": 12}
        self.assertEqual(
            say("analysis.difference", params, out),
            "Différence de Parcelles et Tampon : nouvelle couche Parcelles hors zone, 12 entités.",
        )

    def test_difference_empty_layer_is_named(self):
        params = {"layer_id": "parcelles_2", "overlay_layer_id": "tampon_3"}
        out = {"layer_id": "x_4", "name": "Vide", "feature_count": 0}
        text = say("analysis.difference", params, out)
        self.assertIn("nouvelle couche Vide, 0 entité", text)
        self.assertEqual(
            say("analysis.difference", params, None, lang="en"), "Difference of Parcelles and Tampon."
        )

    def test_select_by_attribute_operators(self):
        params = {"layer_id": "parcelles_2", "field": "zone", "operator": "begins_with", "value": "U"}
        self.assertEqual(
            say("analysis.select_by_attribute", params),
            "Sélection dans Parcelles des entités dont le champ zone commence par « U ».",
        )
        for op in ("eq", "ne", "lt", "lte", "gt", "gte", "contains", "begins_with"):
            for lang in ("fr", "en"):
                text = say("analysis.select_by_attribute", dict(params, operator=op), lang=lang)
                self.assertIn(" %s « U »" % texts.tr(lang, "sum_op_" + op) if lang == "fr"
                              else ' %s "U"' % texts.tr(lang, "sum_op_" + op), text)

    def test_isochrone(self):
        params = {
            "layer_id": "routes_9",
            "origin": {"x": 1, "y": 2, "epsg": 2154},
            "mode": "walk",
            "duration": {"value": 10, "unit": "min"},
        }
        self.assertEqual(
            say("analysis.isochrone", params),
            "Zone accessible en 10 min à pied sur le réseau routes_9.",  # repli : l'identifiant
        )
        self.assertEqual(
            say("analysis.isochrone", dict(params, mode="car"), lang="en"),
            "Area reachable in 10 min by car on the network routes_9.",
        )

    def test_shortest_path(self):
        params = {"layer_id": "routes_9", "mode": "walk"}
        self.assertEqual(
            say("network.shortest_path", params),
            "Plus court chemin à pied sur le réseau routes_9.",  # repli : l'identifiant
        )
        out = {
            "layer_id": "c_1", "name": "Chemin", "feature_count": 1, "crs": "EPSG:2154",
            "length": {"value": 1250.0, "unit": "m"}, "duration": {"value": 900.0, "unit": "s"},
        }
        self.assertEqual(
            say("network.shortest_path", params, out),
            "Plus court chemin à pied sur le réseau routes_9 : 1,25 km, 15 min, nouvelle couche Chemin, 1 entité.",
        )
        self.assertEqual(
            say("network.shortest_path", dict(params, mode="car"), dict(out, length={"value": 600.0, "unit": "m"},
                                                                   duration={"value": 43.2, "unit": "s"}), lang="en"),
            "Shortest path by car on the network routes_9: 600 m, 43 s, new layer Chemin, 1 feature.",
        )
        # Une durée mêlant minutes et secondes, puis des heures.
        for seconds, text in ((432.0, "7 min 12 s"), (3900.0, "1 h 05 min")):
            self.assertIn(text, say("network.shortest_path", params, dict(out, duration={"value": seconds, "unit": "s"})))
        # Résultat illisible : phrase des paramètres, avec la couche.
        self.assertIn(
            "nouvelle couche Chemin",
            say("network.shortest_path", params, {"name": "Chemin", "feature_count": 1}),
        )

    def test_prepare(self):
        params = {"layer_id": "chemins_9", "tolerance": {"value": 1.0, "unit": "m"}}
        self.assertEqual(
            say("network.prepare", params),
            "Préparation du réseau de chemins chemins_9, accrochage des extrémités à 1 m.",  # repli : l'identifiant
        )
        out = {"layer_id": "r_1", "name": "Réseau", "feature_count": 12, "crs": "EPSG:2154"}
        self.assertEqual(
            say("network.prepare", params, out),
            "Préparation du réseau de chemins chemins_9, accrochage des extrémités à 1 m"
            " : réseau préparé, 12 tronçons, nouvelle couche Réseau.",
        )
        self.assertEqual(
            say("network.prepare", dict(params, tolerance={"value": 0.5, "unit": "km"}, work_epsg=2154),
                dict(out, feature_count=1), lang="en"),
            "Preparation of the path network chemins_9, endpoints snapped within 0.5 km, computed in EPSG:2154"
            ": network prepared, 1 segment, new layer Réseau.",
        )
        # Résultat illisible : phrase des paramètres seule.
        self.assertEqual(say("network.prepare", params, {"name": "Réseau"}), say("network.prepare", params))

    def test_count_points_in_polygon(self):
        params = {"layer_id": "parcelles_2", "points_layer_id": "gares_1"}
        out = {
            "layer_id": "z_5",
            "name": "Décompte",
            "feature_count": 3,
            "rows": [
                {"label": "A", "values": {"count": {"value": 1, "unit": "points"}}},
                {"label": "B", "values": {"count": {"value": 4, "unit": "points"}}},
            ],
            "truncated": False,
        }
        self.assertEqual(
            say("analysis.count_points_in_polygon", params, out),
            "Décompte des points de Gares dans chaque zone de Parcelles : nouvelle couche "
            "Décompte, 3 entités ; zone la plus fournie : B, 4 points.",
        )

    def test_weighted_count_names_the_field(self):
        params = {"layer_id": "parcelles_2", "points_layer_id": "gares_1", "weight_field": "voyageurs"}
        self.assertTrue(
            say("analysis.count_points_in_polygon", params).startswith(
                "Décompte des points de Gares dans chaque zone de Parcelles, avec la somme du champ voyageurs"
            )
        )
        self.assertIn("with the sum of the voyageurs field", say("analysis.count_points_in_polygon", params, lang="en"))


class DissolveSummaryTest(unittest.TestCase):
    PARAMS = {"layer_id": "parcelles_2", "fields": ["commune", "zone"]}

    def test_dissolve(self):
        out = {"name": "Fusion", "feature_count": 2}
        self.assertEqual(
            say("analysis.dissolve", self.PARAMS, out),
            "Fusion des entités de Parcelles par commune, zone : nouvelle couche Fusion, 2 entités.",
        )
        self.assertEqual(
            say("analysis.dissolve", self.PARAMS, out, lang="en"),
            "Dissolve of the features of Parcelles by commune, zone: new layer Fusion, 2 features.",
        )

    def test_without_result_only_parameters(self):
        self.assertEqual(
            say("analysis.dissolve", self.PARAMS), "Fusion des entités de Parcelles par commune, zone."
        )


class JoinTableSummaryTest(unittest.TestCase):
    PARAMS = {"layer_id": "parcelles_2", "table_layer_id": "prix_4", "field": "id", "table_field": "id"}

    def test_join(self):
        out = {"name": "Jointure", "feature_count": 4, "unmatched_count": 0}
        self.assertEqual(
            say("analysis.join_table", self.PARAMS, out),
            "Jointure du tableau Prix à la couche Parcelles par le champ id : nouvelle couche Jointure, 4 entités.",
        )
        self.assertEqual(
            say("analysis.join_table", self.PARAMS, out, lang="en"),
            "Join of the table Prix to the layer Parcelles on the field id: new layer Jointure, 4 features.",
        )

    def test_different_field_names_and_unmatched(self):
        params = dict(self.PARAMS, table_field="CODGEO")
        out = {"name": "Jointure", "feature_count": 4, "unmatched_count": 1}
        text = say("analysis.join_table", params, out)
        self.assertIn("par le champ id = CODGEO", text)
        self.assertTrue(text.endswith("4 entités ; sans correspondance dans le tableau : 1 entité."), text)

    def test_without_result_only_parameters(self):
        self.assertEqual(
            say("analysis.join_table", self.PARAMS),
            "Jointure du tableau Prix à la couche Parcelles par le champ id.",
        )


class NearestSummaryTest(unittest.TestCase):
    PARAMS = {"layer_id": "parcelles_2", "target_layer_id": "gares_1"}

    def test_nearest(self):
        out = {"name": "Voisin", "feature_count": 4, "unmatched_count": 0}
        self.assertEqual(
            say("analysis.nearest", self.PARAMS, out),
            "Voisin le plus proche dans Gares pour chaque entité de Parcelles : nouvelle couche Voisin, 4 entités.",
        )
        self.assertEqual(
            say("analysis.nearest", self.PARAMS, out, lang="en"),
            "Nearest neighbour in Gares for each feature of Parcelles: new layer Voisin, 4 features.",
        )

    def test_limit_and_unmatched(self):
        params = dict(self.PARAMS, max_distance={"value": 500, "unit": "m"})
        out = {"name": "Voisin", "feature_count": 4, "unmatched_count": 3}
        text = say("analysis.nearest", params, out)
        self.assertIn("à moins de 500 m", text)
        self.assertTrue(text.endswith("4 entités ; sans voisin : 3 entités."), text)

    def test_without_result_only_parameters(self):
        self.assertEqual(
            say("analysis.nearest", self.PARAMS),
            "Voisin le plus proche dans Gares pour chaque entité de Parcelles.",
        )


class DistanceMatrixSummaryTest(unittest.TestCase):
    PARAMS = {"layer_id": "parcelles_2", "label_field": "nom", "target_layer_id": "gares_1", "target_label_field": "nom"}
    OUT = {
        "file": "C:/d/3-analysis.distance_matrix.csv",
        "pair_count": 2,
        "rows": [
            {"label": "A → G1", "values": {"distance": {"value": 120.4, "unit": "m"}}},
            {"label": "B → G1", "values": {"distance": {"value": 15.0, "unit": "m"}}},
        ],
        "truncated": False,
    }

    def test_the_table_is_a_file_with_its_shortest_pair(self):
        self.assertEqual(
            say("analysis.distance_matrix", self.PARAMS, self.OUT),
            "Distances entre les points de Parcelles et ceux de Gares : tableau "
            "3-analysis.distance_matrix.csv, 2 paires ; la plus courte : B → G1, 15 m.",
        )
        self.assertEqual(
            say("analysis.distance_matrix", self.PARAMS, self.OUT, lang="en"),
            "Distances between the points of Parcelles and those of Gares: table "
            "3-analysis.distance_matrix.csv, 2 pairs; shortest: B → G1, 15 m.",
        )

    def test_neighbors_and_work_system_are_named(self):
        params = dict(self.PARAMS, neighbors=3, work_epsg=2154)
        text = say("analysis.distance_matrix", params, self.OUT)
        self.assertIn(", les 3 plus proches de chaque point de départ", text)
        self.assertIn("EPSG:2154", text)

    def test_a_truncated_table_names_no_shortest_pair(self):
        text = say("analysis.distance_matrix", self.PARAMS, dict(self.OUT, truncated=True))
        self.assertEqual(
            text, "Distances entre les points de Parcelles et ceux de Gares : fichier 3-analysis.distance_matrix.csv."
        )

    def test_no_path_is_shown(self):
        self.assertNotIn("C:/", say("analysis.distance_matrix", self.PARAMS, self.OUT))

    def test_without_result_only_parameters(self):
        self.assertEqual(
            say("analysis.distance_matrix", self.PARAMS),
            "Distances entre les points de Parcelles et ceux de Gares.",
        )

    def test_an_unreadable_neighbors_value_falls_back(self):
        self.assertNotIn("plus proches", say("analysis.distance_matrix", dict(self.PARAMS, neighbors=0)))


class StatisticsByCategorySummaryTest(unittest.TestCase):
    PARAMS = {"layer_id": "parcelles_2", "category_field": "zonage"}
    OUT = {
        "file": "C:/d/cassini/3-analysis.statistics_by_category.csv",
        "rows": [
            {"label": "U", "values": {"count": {"value": 5, "unit": "entités"}}},
            {"label": "N", "values": {"count": {"value": 3, "unit": "entités"}}},
        ],
        "truncated": False,
    }

    def test_the_table_is_a_file_with_its_largest_category(self):
        self.assertEqual(
            say("analysis.statistics_by_category", self.PARAMS, self.OUT),
            "Statistiques par catégorie du champ zonage de Parcelles : tableau "
            "3-analysis.statistics_by_category.csv, 2 catégories ; catégorie la plus fournie : U, 5 entités.",
        )
        self.assertEqual(
            say("analysis.statistics_by_category", self.PARAMS, self.OUT, lang="en"),
            "Statistics by category of the field zonage of Parcelles: table "
            "3-analysis.statistics_by_category.csv, 2 categories; largest category: U, 5 features.",
        )

    def test_the_sum_field_is_named(self):
        text = say("analysis.statistics_by_category", dict(self.PARAMS, sum_field="surface"))
        self.assertEqual(text, "Statistiques par catégorie du champ zonage de Parcelles, avec la somme du champ surface.")

    def test_a_truncated_table_names_no_largest_category(self):
        text = say("analysis.statistics_by_category", self.PARAMS, dict(self.OUT, truncated=True))
        self.assertEqual(
            text,
            "Statistiques par catégorie du champ zonage de Parcelles : fichier 3-analysis.statistics_by_category.csv.",
        )

    def test_no_path_is_shown(self):
        self.assertNotIn("C:/", say("analysis.statistics_by_category", self.PARAMS, self.OUT))

    def test_an_unreadable_parameter_falls_back(self):
        self.assertNotIn("zonage", say("analysis.statistics_by_category", {"layer_id": "parcelles_2"}))


class SumLineLengthsSummaryTest(unittest.TestCase):
    PARAMS = {"layer_id": "communes_2", "lines_layer_id": "routes_1"}

    def test_lengths_in_meters_by_default(self):
        out = {"name": "Longueurs", "feature_count": 3}
        self.assertEqual(
            say("analysis.sum_line_lengths", self.PARAMS, out),
            "Longueur des lignes de routes_1 dans chaque polygone de communes_2, en m : "
            "nouvelle couche Longueurs, 3 entités.",
        )

    def test_unit_and_work_system(self):
        params = dict(self.PARAMS, unit="km", work_epsg=2154)
        out = {"name": "Longueurs", "feature_count": 3}
        text = say("analysis.sum_line_lengths", params, out, lang="en")
        self.assertEqual(
            text,
            "Length of the lines of routes_1 in each polygon of communes_2, in km, computed in EPSG:2154: "
            "new layer Longueurs, 3 features.",
        )

    def test_an_unknown_unit_falls_back(self):
        self.assertNotIn("mi", say("analysis.sum_line_lengths", dict(self.PARAMS, unit="mi")).split())


class AreaSummaryTest(unittest.TestCase):
    PARAMS = {"layer_id": "parcelles_2", "unit": "ha"}
    OUT = {"layer_id": "s_3", "name": "Surface", "feature_count": 4, "crs": "EPSG:2154",
           "field": "area_ha", "unit": "ha"}

    def test_hectares_name_the_field_and_the_new_layer(self):
        self.assertEqual(
            say("analysis.area", self.PARAMS, self.OUT),
            "Surface des entités de Parcelles, en hectares : champ area_ha, nouvelle couche Surface, 4 entités.",
        )

    def test_square_meters_and_work_system_in_english(self):
        out = dict(self.OUT, field="area_m2", unit="m2")
        text = say("analysis.area", dict(self.PARAMS, unit="m2", work_epsg=2154), out, lang="en")
        self.assertEqual(
            text,
            "Area of the features of Parcelles, in square meters, computed in EPSG:2154: "
            "field area_m2, new layer Surface, 4 features.",
        )

    def test_before_the_result_the_sentence_has_no_layer_name(self):
        self.assertEqual(
            say("analysis.area", self.PARAMS), "Surface des entités de Parcelles, en hectares."
        )

    def test_an_unknown_unit_falls_back(self):
        self.assertNotIn("Surface des entités", say("analysis.area", dict(self.PARAMS, unit="km2")))


class OtherCommandsTest(unittest.TestCase):
    def test_layer_add_shows_only_the_file_name(self):
        params = {"path": "C:\\Users\\camille\\donnees\\gares.gpkg"}
        out = {"layer_id": "g_1", "name": "Gares", "source_crs": "EPSG:4326",
               "project_crs": "EPSG:2154", "reprojected": True}
        text = say("layer.add", params, out)
        self.assertEqual(
            text,
            "Fichier gares.gpkg ouvert : couche Gares, reprojetée de EPSG:4326 vers EPSG:2154.",
        )
        self.assertEqual(say("layer.add", {"path": "/home/c/gares.gpkg"}), "Ouverture du fichier gares.gpkg.")

    def test_layer_add_of_a_table_shows_only_the_file_name(self):
        out = {"layer_id": "p_1", "name": "prix", "source_crs": "", "project_crs": "EPSG:2154", "reprojected": False}
        self.assertEqual(
            say("layer.add", {"table": r"C:\donnees\prix.csv"}, out), "Fichier prix.csv ouvert : couche prix."
        )
        self.assertEqual(say("layer.add", {"table": "donnees/prix.csv"}), "Ouverture du fichier prix.csv.")

    def test_layer_add_of_a_raster_shows_only_the_file_name(self):
        out = {"kind": "raster", "layer_id": "r_1", "name": "mnt", "source_crs": "EPSG:2154",
               "project_crs": "EPSG:2154", "reprojected": False}
        self.assertEqual(say("layer.add", {"raster": r"C:\dem\mnt.tif"}, out), "Raster mnt.tif ouvert : couche mnt.")
        self.assertEqual(say("layer.add", {"raster": "dem/mnt.tif"}), "Ouverture du raster mnt.tif.")

    def test_layer_describe(self):
        out = {"name": "Gares", "fields": [{"name": "nom"}], "feature_count": 12, "geometry": "Point"}
        self.assertEqual(
            say("layer.describe", {"layer_id": "gares_1"}, out),
            "Description de Gares : 12 entités, 1 champ, géométrie Point.",
        )

    def test_export_pdf_never_shows_an_absolute_path(self):
        out = {"file": "/home/camille/projet/cassini/2-layout.export_pdf.pdf", "page_count": 1}
        text = say("layout.export_pdf", {"title": "Parcelles près des gares"}, out)
        self.assertEqual(
            text,
            "Carte « Parcelles près des gares » exportée en PDF : fichier "
            "2-layout.export_pdf.pdf, 1 page.",
        )
        self.assertNotIn("/home", text)
        windows = dict(out, file="C:\\Projets\\out\\2-layout.export_pdf.pdf", page_count=2)
        text = say("layout.export_pdf", {"title": "T"}, windows, lang="en")
        self.assertEqual(text, 'Map "T" exported to PDF: file 2-layout.export_pdf.pdf, 2 pages.')

    def test_export_pdf_names_the_remote_layers_left_out(self):
        out = {"file": "/home/c/1-layout.export_pdf.pdf", "page_count": 1, "skipped_layers": ["Fond OSM", "Ortho"]}
        self.assertEqual(
            say("layout.export_pdf", {"title": "T"}, out),
            "Carte « T » exportée en PDF : fichier 1-layout.export_pdf.pdf, 1 page ; "
            "couches distantes écartées : Fond OSM, Ortho.",
        )
        self.assertEqual(
            say("layout.export_pdf", {"title": "T"}, out, lang="en"),
            'Map "T" exported to PDF: file 1-layout.export_pdf.pdf, 1 page; remote layers left out: Fond OSM, Ortho.',
        )
        # Aucune couche écartée : la phrase d'avant, sans rien en plus.
        clean = dict(out, skipped_layers=[])
        self.assertEqual(
            say("layout.export_pdf", {"title": "T"}, clean),
            "Carte « T » exportée en PDF : fichier 1-layout.export_pdf.pdf, 1 page.",
        )

    def test_export_atlas_sentences(self):
        params = {"title": "Atlas des parcelles", "coverage_layer_id": "parcelles_2"}
        # Avant le résultat : le plan dit déjà que les couches distantes ne sont pas dessinées.
        self.assertEqual(
            summary.label("layout.export_atlas", params, "fr", qgis_name),
            "Export PDF de l'atlas « Atlas des parcelles », une page par entité de Parcelles "
            "(les couches distantes ne sont pas dessinées)",
        )
        out = {"file": "/home/c/2-layout.export_atlas.pdf", "page_count": 12, "skipped_layers": ["Fond OSM"]}
        self.assertEqual(
            say("layout.export_atlas", params, out),
            "Atlas « Atlas des parcelles » exporté en PDF, une page par entité de Parcelles : "
            "fichier 2-layout.export_atlas.pdf, 12 pages ; couches distantes écartées : Fond OSM.",
        )
        self.assertNotIn("/home", say("layout.export_atlas", params, out))
        self.assertEqual(
            say("layout.export_atlas", params, dict(out, skipped_layers=[]), lang="en"),
            'Atlas "Atlas des parcelles" exported to PDF, one page per feature of Parcelles: '
            "file 2-layout.export_atlas.pdf, 12 pages.",
        )

    def test_export_pdf_says_when_an_empty_result_framed_the_inputs(self):
        out = {"file": "/home/c/5-layout.export_pdf.pdf", "page_count": 1}
        focus = {"results": [{"layer_id": "d", "label": "Parcelles"}], "hidden": [], "frame": ["plu"],
                 "framed_on": "inputs", "hide_band_labels": True}
        self.assertEqual(
            say("layout.export_pdf", {"title": "Parcelles", "focus": focus}, out),
            "Carte « Parcelles » exportée en PDF : fichier 5-layout.export_pdf.pdf, 1 page "
            "(résultat vide, carte cadrée sur les couches d'entrée).",
        )
        self.assertEqual(
            say("layout.export_pdf", {"title": "P", "focus": focus}, out, lang="en"),
            'Map "P" exported to PDF: file 5-layout.export_pdf.pdf, 1 page (empty result, map framed on the input layers).',
        )
        # Tous vides sans couche d'entrée ; une partie des résultats vides.
        self.assertTrue(say("layout.export_pdf", {"title": "P", "focus": dict(focus, framed_on="visible_layers", frame=[])},
                            out).endswith("1 page (résultat vide)."))
        some = dict(focus, framed_on="results", frame=["a"],
                    results=[{"layer_id": "a", "label": "A"}, {"layer_id": "b", "label": "B"},
                             {"layer_id": "c", "label": "C"}])
        self.assertTrue(say("layout.export_pdf", {"title": "P", "focus": some}, out)
                        .endswith("1 page (2 résultats vides sur 3)."))
        self.assertTrue(say("layout.export_pdf", {"title": "P", "focus": some}, out, lang="en")
                        .endswith("1 page (2 empty results out of 3)."))
        # Cadré sur le résultat, sans mise en évidence, ou illisible : rien de plus.
        for extra in ({"focus": dict(focus, framed_on="results")}, {}, {"focus": "inputs"}):
            text = say("layout.export_pdf", dict({"title": "P"}, **extra), out)
            self.assertEqual(text, "Carte « P » exportée en PDF : fichier 5-layout.export_pdf.pdf, 1 page.")

    def test_export_pdf_names_the_scale_held(self):
        out = {"file": "/home/c/3-layout.export_pdf.pdf", "page_count": 1, "scale": 25000}
        self.assertEqual(
            say("layout.export_pdf", {"title": "Gares", "scale": 25000}, out),
            "Carte « Gares » exportée en PDF au 1:25 000 : fichier 3-layout.export_pdf.pdf, 1 page.",
        )
        self.assertEqual(
            say("layout.export_pdf", {"title": "Gares", "scale": 1250000}, dict(out, scale=1250000), lang="en"),
            'Map "Gares" exported to PDF at 1:1,250,000: file 3-layout.export_pdf.pdf, 1 page.',
        )
        # Sans échelle dans le résultat, rien n'est annoncé ; une valeur illisible non plus.
        for result in (dict(out, scale=None), dict(out, scale="25000"), dict(out, scale=True)):
            self.assertNotIn("1:", say("layout.export_pdf", {"title": "Gares"}, result))
        self.assertEqual(
            say("layout.export_pdf", {"title": "Gares", "scale": 500}, {"file": "a.pdf", "scale": 500}),
            "Carte « Gares » exportée en PDF au 1:500 : fichier a.pdf.",
        )
        # Résultat absent : l'échelle des paramètres est dite quand même.
        self.assertEqual(
            say("layout.export_pdf", {"title": "Gares", "scale": 25000}, None),
            "Carte « Gares » exportée en PDF au 1:25 000.",
        )
        self.assertNotIn("1:", say("layout.export_pdf", {"title": "Gares", "scale": None}, None))
        # Résultat sans échelle lisible : celle des paramètres est dite.
        for result in ({"file": "a.pdf"}, {"file": "a.pdf", "scale": None}):
            self.assertEqual(
                say("layout.export_pdf", {"title": "Gares", "scale": 25000}, result),
                "Carte « Gares » exportée en PDF au 1:25 000 : fichier a.pdf.",
            )

    def test_inventory_models_and_about(self):
        self.assertEqual(
            say("project.inventory", {}, {"layers": [{}, {}]}), "Inventaire du projet : 2 couches."
        )
        self.assertEqual(
            say("model.list", {}, {"folder": "/x", "models": [{"file": "q.gguf"}]}, lang="en"),
            "Search for local models: 1 model.",
        )
        self.assertEqual(
            say("system.about", {}, {}), "Le noyau Cassini répond et son protocole est compatible."
        )


CONVERT = {"mgrs": "31UDQ4825111750", "to": ["mgrs", "utm"]}
CONVERT_OUT = {
    "mgrs": "31UDQ4825111750",
    "utm": {"x": 448251.0, "y": 5411750.6, "epsg": 32631},
}


class CoordConvertTest(unittest.TestCase):
    def test_the_rendered_forms_are_shown_in_the_asked_order(self):
        self.assertEqual(
            say("coord.convert", CONVERT, CONVERT_OUT),
            "Point converti : en MGRS : 31UDQ4825111750 ; en UTM 31N : 448251 E, 5411750 N.",
        )
        self.assertEqual(
            say("coord.convert", CONVERT, CONVERT_OUT, lang="en"),
            "Point converted: in MGRS: 31UDQ4825111750; in UTM 31N: 448251 E, 5411750 N.",
        )

    def test_wgs84_shows_latitude_then_longitude_with_hemispheres(self):
        params = {"point": {"x": -3, "y": -1, "epsg": 4326}, "to": ["wgs84", "utm"]}
        result = {
            "wgs84": {"x": -3.0, "y": -1.0, "epsg": 4326},
            "utm": {"x": 500000.0, "y": 9889469.841, "epsg": 32730},
        }
        self.assertEqual(
            say("coord.convert", params, result),
            "Point converti : en WGS84 : 1,0000000° S, 3,0000000° O ; "
            "en UTM 30S : 500000 E, 9889469 N.",
        )
        self.assertEqual(
            say("coord.convert", params, result, lang="en"),
            "Point converted: in WGS84: 1.0000000° S, 3.0000000° W; "
            "in UTM 30S: 500000 E, 9889469 N.",
        )

    def test_without_result_only_the_asked_forms(self):
        self.assertEqual(
            say("coord.convert", CONVERT), "Conversion du point vers MGRS, UTM."
        )
        self.assertEqual(
            say("coord.convert", CONVERT, {}, lang="en"), "Conversion of the point to MGRS, UTM."
        )

    def test_unreadable_values_fall_back(self):
        catalogue = [{"id": "coord.convert", "description_fr": "Convertit un point."}]
        for params, result in [
            ({"to": ["lambert"]}, CONVERT_OUT),
            ({"to": "mgrs"}, CONVERT_OUT),
            (CONVERT, {"mgrs": "31UDQ", "utm": {"x": 1, "y": 2, "epsg": 2154}}),
        ]:
            self.assertEqual(
                say("coord.convert", params, result, catalogue=catalogue),
                "Convertit un point. Terminée.",
            )


MEASURE = {
    "from": {"x": 2.3522, "y": 48.8566, "epsg": 4326},
    "to": {"x": 5.3698, "y": 43.2965, "epsg": 4326},
}
MEASURE_OUT = {
    "distance": {"value": 660503.512, "unit": "m"},
    "azimuth": {"value": 157.957382201, "unit": "deg"},
    "back_azimuth": {"value": 340.1, "unit": "deg"},
}
DESTINATION = {
    "from": {"x": 448251.0, "y": 5411750.0, "epsg": 32631},
    "azimuth": {"value": 100, "unit": "gon"},
    "distance": {"value": 1.5, "unit": "km"},
}
DESTINATION_OUT = {"point": {"x": 449750.981, "y": 5411751.338, "epsg": 32631}}
INTERSECTION = {
    "first": {"x": 2.0, "y": 48.0, "epsg": 4326},
    "first_azimuth": {"value": 45},
    "second": {"x": 2.2, "y": 48.0, "epsg": 4326},
    "second_azimuth": {"value": 315},
}
INTERSECTION_OUT = {
    "point": {"x": 2.1, "y": 48.047609571, "epsg": 4326},
    "distance_from_first": {"value": 7469.237, "unit": "m"},
    "distance_from_second": {"value": 7469.237, "unit": "m"},
}


class GeoTest(unittest.TestCase):
    def test_distance_and_azimuths_are_shown(self):
        self.assertEqual(
            say("geo.distance_azimuth", MEASURE, MEASURE_OUT),
            "Distance géodésique : 660,504 km, azimut 157,9574°, contre-azimut 340,1°.",
        )
        self.assertEqual(
            say("geo.distance_azimuth", MEASURE, MEASURE_OUT, lang="en"),
            "Geodesic distance: 660.504 km, azimuth 157.9574°, back azimuth 340.1°.",
        )
        grads = dict(MEASURE_OUT, distance={"value": 39.528, "unit": "m"},
                     azimuth={"value": 61.9, "unit": "gon"},
                     back_azimuth={"value": 261.9, "unit": "gon"})
        self.assertEqual(
            say("geo.distance_azimuth", MEASURE, grads),
            "Distance géodésique : 39,528 m, azimut 61,9 gon, contre-azimut 261,9 gon.",
        )
        self.assertEqual(
            say("geo.distance_azimuth", MEASURE),
            "Mesure de la distance et de l'azimut entre deux points.",
        )

    def test_a_grid_bearing_says_gisement(self):
        grid = dict(MEASURE, north="grid")
        out = dict(MEASURE_OUT, north="grid",
                   convergence={"value": 1.2, "unit": "deg"})
        self.assertEqual(
            say("geo.distance_azimuth", grid, out),
            "Distance géodésique : 660,504 km, gisement 157,9574°, contre-gisement 340,1°.",
        )
        self.assertEqual(
            say("geo.distance_azimuth", grid, out, lang="en"),
            "Geodesic distance: 660.504 km, grid bearing 157.9574°, back grid bearing 340.1°.",
        )
        self.assertEqual(
            say("geo.distance_azimuth", grid),
            "Mesure de la distance et du gisement entre deux points.",
        )
        # `north: "true"` écrit reste un azimut.
        self.assertEqual(
            say("geo.distance_azimuth", dict(MEASURE, north="true"), MEASURE_OUT),
            "Distance géodésique : 660,504 km, azimut 157,9574°, contre-azimut 340,1°.",
        )
        point = dict(DESTINATION, north="grid", utm_zone=31)
        self.assertEqual(
            say("geo.destination_point", point, DESTINATION_OUT),
            "Point atteint à 1,5 km, gisement 100 gon : UTM 31N 449750 E, 5411751 N.",
        )
        self.assertEqual(
            say("geo.destination_point", point, {}, lang="en"),
            "Point at 1.5 km, grid bearing 100 gon.",
        )

    def test_a_magnetic_azimuth_says_so_with_its_declination_and_warning(self):
        magnetic = dict(MEASURE, north="magnetic")
        out = dict(MEASURE_OUT, north="magnetic", date="2026-05-01",
                   declination={"value": 2.95, "unit": "deg"})
        self.assertEqual(
            say("geo.distance_azimuth", magnetic, out),
            "Distance géodésique : 660,504 km, azimut magnétique 157,9574°, "
            "contre-azimut magnétique 340,1° (déclinaison 2,95° au 2026-05-01).",
        )
        self.assertEqual(
            say("geo.distance_azimuth", magnetic, out, lang="en"),
            "Geodesic distance: 660.504 km, magnetic azimuth 157.9574°, "
            "back magnetic azimuth 340.1° (declination 2.95° on 2026-05-01).",
        )
        self.assertEqual(
            say("geo.distance_azimuth", magnetic),
            "Mesure de la distance et de l'azimut magnétique entre deux points.",
        )
        # L'avertissement du noyau est affiché tel quel, sans double point final.
        late = dict(out, date="2031-03-01",
                    warning="La date du 2031-03-01 est hors de la période de validité.")
        self.assertEqual(
            say("geo.distance_azimuth", magnetic, late),
            "Distance géodésique : 660,504 km, azimut magnétique 157,9574°, "
            "contre-azimut magnétique 340,1° (déclinaison 2,95° au 2031-03-01). "
            "Attention : La date du 2031-03-01 est hors de la période de validité.",
        )
        # Un `north` illisible (plan pas encore validé) : l'azimut ordinaire, sans exception.
        for odd in (["magnetic"], {"x": 1}, 3):
            self.assertEqual(
                say("geo.distance_azimuth", dict(MEASURE, north=odd), MEASURE_OUT),
                "Distance géodésique : 660,504 km, azimut 157,9574°, contre-azimut 340,1°.",
            )
        point = dict(DESTINATION, north="magnetic", date="2026-05-01")
        reached = dict(DESTINATION_OUT, north="magnetic", date="2026-05-01",
                       declination={"value": 1.5, "unit": "gon"})
        self.assertEqual(
            say("geo.destination_point", point, reached),
            "Point atteint à 1,5 km, azimut magnétique 100 gon : UTM 31N 449750 E, "
            "5411751 N (déclinaison 1,5 gon au 2026-05-01).",
        )
        self.assertEqual(
            say("geo.destination_point", point, {}, lang="en"),
            "Point at 1.5 km, magnetic azimuth 100 gon.",
        )

    def test_the_reached_point_is_shown(self):
        self.assertEqual(
            say("geo.destination_point", DESTINATION, DESTINATION_OUT),
            "Point atteint à 1,5 km, azimut 100 gon : UTM 31N 449750 E, 5411751 N.",
        )
        self.assertEqual(
            say("geo.destination_point", DESTINATION, {}, lang="en"),
            "Point at 1.5 km, azimuth 100 gon.",
        )
        wgs84 = {"point": {"x": -3.5, "y": 48.25, "epsg": 4326}}
        self.assertEqual(
            say("geo.destination_point", DESTINATION, wgs84, lang="en"),
            "Point reached at 1.5 km, azimuth 100 gon: 48.2500000° N, 3.5000000° W.",
        )

    def test_the_intersection_is_shown_with_its_distances(self):
        self.assertEqual(
            say("geo.bearing_intersection", INTERSECTION, INTERSECTION_OUT),
            "Recoupement des visées 45° et 315° : 48,0476096° N, 2,1000000° E, "
            "à 7,469 km de la première station et 7,469 km de la seconde.",
        )
        self.assertEqual(
            say("geo.bearing_intersection", INTERSECTION, None, lang="en"),
            "Intersection of the bearings 45° and 315°.",
        )

    def test_unreadable_values_fall_back(self):
        catalogue = [
            {"id": "geo.destination_point", "description_fr": "Point atteint."},
            {"id": "geo.distance_azimuth", "description_fr": "Distance et azimuts."},
        ]
        bad_point = {"point": {"x": 1, "y": 2, "epsg": 2154}}
        self.assertEqual(
            say("geo.destination_point", DESTINATION, bad_point, catalogue=catalogue),
            "Point atteint. Terminée.",
        )
        self.assertEqual(
            say("geo.destination_point", dict(DESTINATION, azimuth={"value": 1, "unit": "rad"}),
                catalogue=catalogue),
            "Point atteint. Terminée.",
        )
        self.assertEqual(
            say("geo.distance_azimuth", MEASURE, dict(MEASURE_OUT, distance=12),
                catalogue=catalogue),
            "Distance et azimuts. Terminée.",
        )


TRANSFORM = {"point": {"x": 3, "y": 46.5, "epsg": 4326}, "target_epsg": 2154}
TRANSFORM_OUT = {"point": {"x": 700000.0000004, "y": 6599999.99961, "epsg": 2154}}


REPROJECT = {"layer_id": "gares_1", "target_epsg": 2154}
REPROJECT_OUT = {"layer_id": "r_5", "name": "1-data.reproject", "feature_count": 5, "crs": "EPSG:2154"}


class ReprojectTest(unittest.TestCase):
    def test_the_new_layer_is_named_with_its_code(self):
        self.assertEqual(
            say("data.reproject", REPROJECT, REPROJECT_OUT),
            "Couche Gares reprojetée en EPSG:2154 : nouvelle couche 1-data.reproject, 5 entités.",
        )
        self.assertEqual(
            say("data.reproject", REPROJECT, REPROJECT_OUT, lang="en"),
            "Layer Gares reprojected to EPSG:2154: new layer 1-data.reproject, 5 features.",
        )

    def test_without_result_only_parameters(self):
        self.assertEqual(say("data.reproject", REPROJECT), "Couche Gares reprojetée en EPSG:2154.")
        self.assertEqual(
            say("data.reproject", dict(REPROJECT, layer_id="step:1"), step_names={1: BUFFER_OUT}),
            "Couche Tampon reprojetée en EPSG:2154.",
        )

    def test_unreadable_code_falls_back_to_the_description(self):
        catalogue = [{"id": "data.reproject", "description_fr": "Reprojette une couche."}]
        for bad in ("2154", None, 2154.5):
            self.assertEqual(
                say("data.reproject", dict(REPROJECT, target_epsg=bad), catalogue=catalogue),
                "Reprojette une couche. Terminée.",
            )


CONVERT_RASTER = {"raster": "mnt/dalle.asc", "assign_epsg": 2154}
CONVERT_RASTER_OUT = {"file": "C:/d/cassini/1-data.convert_raster.tif", "epsg": 2154}


class ConvertRasterTest(unittest.TestCase):
    def test_the_file_is_named_without_its_folder(self):
        self.assertEqual(
            say("data.convert_raster", CONVERT_RASTER, CONVERT_RASTER_OUT),
            "Raster dalle.asc converti en GeoTIFF, système déclaré EPSG:2154 : fichier 1-data.convert_raster.tif.",
        )
        self.assertEqual(
            say("data.convert_raster", CONVERT_RASTER, CONVERT_RASTER_OUT, lang="en"),
            "Raster dalle.asc converted to GeoTIFF, system declared EPSG:2154: file 1-data.convert_raster.tif.",
        )

    def test_the_kept_system_is_said(self):
        self.assertEqual(
            say("data.convert_raster", {"raster": "mnt.img"}, dict(CONVERT_RASTER_OUT, epsg=32632)),
            "Raster mnt.img converti en GeoTIFF : fichier 1-data.convert_raster.tif, en EPSG:32632.",
        )

    def test_a_tif_without_system_is_signalled(self):
        text = say("data.convert_raster", {"raster": "dalle.asc"}, dict(CONVERT_RASTER_OUT, epsg=None))
        self.assertIn("sans code EPSG : les commandes de terrain le refuseront", text)

    def test_label_before_running(self):
        self.assertEqual(
            summary.label("data.convert_raster", CONVERT_RASTER, "fr", qgis_name),
            "Conversion du raster dalle.asc en GeoTIFF, système déclaré EPSG:2154",
        )


DATA_CONVERT = {"layer_id": "gares_1", "format": "gpkg"}
DATA_CONVERT_OUT = {"file": "C:/d/cassini/2-data.convert.gpkg", "format": "gpkg", "feature_count": 5}


class DataConvertTest(unittest.TestCase):
    def test_the_written_file_is_named_without_its_folder(self):
        self.assertEqual(
            say("data.convert", DATA_CONVERT, DATA_CONVERT_OUT),
            "Couche Gares convertie en GeoPackage : fichier 2-data.convert.gpkg, 5 entités.",
        )
        self.assertEqual(
            say("data.convert", DATA_CONVERT, DATA_CONVERT_OUT, lang="en"),
            "Layer Gares converted to GeoPackage: file 2-data.convert.gpkg, 5 features.",
        )

    def test_each_format_has_its_name(self):
        for fmt, shown in (("shp", "Shapefile"), ("geojson", "GeoJSON")):
            self.assertEqual(
                say("data.convert", dict(DATA_CONVERT, format=fmt)),
                "Couche Gares convertie en %s." % shown,
            )

    def test_label_and_step_reference(self):
        self.assertEqual(
            summary.label("data.convert", dict(DATA_CONVERT, format="shp"), "fr", qgis_name),
            "Conversion de la couche Gares en Shapefile",
        )
        self.assertEqual(
            say("data.convert", dict(DATA_CONVERT, layer_id="step:1"), step_names={1: BUFFER_OUT}),
            "Couche Tampon convertie en GeoPackage.",
        )

    def test_one_feature_and_unreadable_count(self):
        self.assertEqual(
            say("data.convert", DATA_CONVERT, dict(DATA_CONVERT_OUT, feature_count=1)),
            "Couche Gares convertie en GeoPackage : fichier 2-data.convert.gpkg, 1 entité.",
        )
        self.assertEqual(
            say("data.convert", DATA_CONVERT, dict(DATA_CONVERT_OUT, feature_count="5")),
            "Couche Gares convertie en GeoPackage : fichier 2-data.convert.gpkg.",
        )

    def test_unknown_format_falls_back_to_the_description(self):
        catalogue = [{"id": "data.convert", "description_fr": "Écrit une couche dans un autre format."}]
        for bad in ("xlsx", None, 3):
            self.assertEqual(
                say("data.convert", dict(DATA_CONVERT, format=bad), catalogue=catalogue),
                "Écrit une couche dans un autre format. Terminée.",
            )


class LayerRemoveTest(unittest.TestCase):
    def test_the_removed_layer_is_named_and_no_file_said_deleted(self):
        result = {"layer_id": "gares_1"}
        self.assertEqual(
            say("layer.remove", {"layer_id": "gares_1"}, result),
            "Couche Gares retirée du projet, aucun fichier effacé.",
        )
        self.assertEqual(
            say("layer.remove", {"layer_id": "gares_1"}, result, lang="en"),
            "Layer Gares removed from the project, no file deleted.",
        )

    def test_label_and_step_reference(self):
        self.assertEqual(
            summary.label("layer.remove", {"layer_id": "gares_1"}, "fr", qgis_name),
            "Retrait de la couche Gares du projet",
        )
        self.assertEqual(
            summary.label("layer.remove", {"layer_id": "gares_1"}, "en", qgis_name),
            "Removal of layer Gares from the project",
        )
        self.assertEqual(
            say("layer.remove", {"layer_id": "step:1"}, {"layer_id": "tampon_3"}, step_names={1: BUFFER_OUT}),
            "Couche Tampon retirée du projet, aucun fichier effacé.",
        )

    def test_a_missing_layer_id_falls_back_to_the_description(self):
        catalogue = [{"id": "layer.remove", "description_fr": "Retire une couche du projet QGIS ouvert, sans effacer son fichier."}]
        for bad in ({}, {"layer_id": ""}, {"layer_id": 3}):
            self.assertEqual(
                say("layer.remove", bad, catalogue=catalogue),
                "Retire une couche du projet QGIS ouvert, sans effacer son fichier. Terminée.",
            )


class TransformPointTest(unittest.TestCase):
    def test_the_reprojected_point_is_shown_with_its_code(self):
        self.assertEqual(
            say("data.transform_point", TRANSFORM, TRANSFORM_OUT),
            "Point reprojeté en EPSG:2154 : x 700000 ; y 6600000.",
        )
        self.assertEqual(
            say("data.transform_point", TRANSFORM, TRANSFORM_OUT, lang="en"),
            "Point reprojected to EPSG:2154: x 700000; y 6600000.",
        )
        decimals = {"point": {"x": 652000.25, "y": 6853000.5, "epsg": 2154}}
        self.assertEqual(
            say("data.transform_point", TRANSFORM, decimals),
            "Point reprojeté en EPSG:2154 : x 652000,25 ; y 6853000,5.",
        )

    def test_wgs84_and_utm_targets_reuse_the_geo_forms(self):
        back = {"point": {"x": 700000, "y": 6600000, "epsg": 2154}, "target_epsg": 4326}
        self.assertEqual(
            say("data.transform_point", back, {"point": {"x": 3.0, "y": 46.5, "epsg": 4326}}),
            "Point reprojeté en EPSG:4326 : 46,5000000° N, 3,0000000° E.",
        )
        utm = dict(back, target_epsg=32631)
        self.assertEqual(
            say("data.transform_point", utm,
                {"point": {"x": 500000.0, "y": 5150000.4, "epsg": 32631}}, lang="en"),
            "Point reprojected to EPSG:32631: UTM 31N 500000 E, 5150000 N.",
        )

    def test_geographic_coordinates_of_another_system_keep_their_decimals(self):
        rgf93 = dict(TRANSFORM, target_epsg=4171)
        self.assertEqual(
            say("data.transform_point", rgf93, {"point": {"x": 3.0, "y": 46.123456789, "epsg": 4171}},
                lang="en"),
            "Point reprojected to EPSG:4171: x 3; y 46.1234568.",
        )

    def test_without_result_only_the_target(self):
        self.assertEqual(
            say("data.transform_point", TRANSFORM), "Reprojection du point en EPSG:2154."
        )
        self.assertEqual(
            say("data.transform_point", TRANSFORM, {}, lang="en"),
            "Reprojection of the point to EPSG:2154.",
        )

    def test_unreadable_values_fall_back(self):
        catalogue = [{"id": "data.transform_point", "description_fr": "Reprojette un point."}]
        for params, result in [
            ({"point": TRANSFORM["point"], "target_epsg": "2154"}, TRANSFORM_OUT),
            (TRANSFORM, {"point": {"x": 1, "y": 2, "epsg": 4326}}),
            (TRANSFORM, {"point": {"x": "1", "y": 2, "epsg": 2154}}),
            (TRANSFORM, {"point": {"x": float("inf"), "y": 2, "epsg": 2154}}),
            (TRANSFORM, {"point": [1, 2]}),
        ]:
            self.assertEqual(
                say("data.transform_point", params, result, catalogue=catalogue),
                "Reprojette un point. Terminée.",
            )


class ReferencesTest(unittest.TestCase):
    def test_step_reference_uses_the_name_rendered_by_the_step(self):
        params = {"layer_id": "parcelles_2", "overlay_layer_id": "step:1.layer_id"}
        self.assertEqual(
            say("analysis.intersect", params, step_names={1: BUFFER_OUT}),
            "Intersection de Parcelles avec Tampon.",
        )
        self.assertEqual(
            say("analysis.intersect", dict(params, overlay_layer_id="step:1"), step_names={1: BUFFER_OUT}),
            "Intersection de Parcelles avec Tampon.",
        )

    def test_step_without_result(self):
        params = {"layer_id": "parcelles_2", "overlay_layer_id": "step:1.layer_id"}
        self.assertEqual(
            say("analysis.intersect", params), "Intersection de Parcelles avec le résultat de l'étape 1."
        )
        self.assertEqual(
            say("analysis.intersect", params, lang="en"),
            "Intersection of Parcelles with the result of step 1.",
        )

    def test_layer_unknown_to_qgis_named_by_a_step(self):
        params = {"layer_id": "parcelles_2", "overlay_layer_id": "t_9"}
        names = {1: {"layer_id": "t_9", "name": "Tampon"}}
        self.assertEqual(say("analysis.intersect", params, step_names=names),
                         "Intersection de Parcelles avec Tampon.")

    def test_layer_name_failure_is_harmless(self):
        def boom(_):
            raise RuntimeError("QGIS")

        text = summary.sentence("analysis.buffer", BUFFER, None, "fr", boom, None)
        self.assertEqual(text, "Zone tampon de 500 m autour de gares_1.")


class FallbackTest(unittest.TestCase):
    CATALOGUE = [{"id": "test.echo", "description_fr": "Renvoie ses paramètres.",
                  "description_en": "Returns its parameters."}]

    def test_unknown_command_uses_the_registry(self):
        self.assertEqual(say("test.echo", {}, {}, catalogue=self.CATALOGUE),
                         "Renvoie ses paramètres. Terminée.")
        self.assertEqual(say("test.echo", {}, {}, lang="en", catalogue=self.CATALOGUE),
                         "Returns its parameters. Done.")

    def test_unreadable_parameters_fall_back(self):
        catalogue = [{"id": "analysis.buffer", "description_fr": "Fait une zone tampon.",
                      "description_en": "Makes a buffer."}]
        self.assertEqual(say("analysis.buffer", {"layer_id": "gares_1"}, catalogue=catalogue),
                         "Fait une zone tampon. Terminée.")
        self.assertEqual(say("analysis.buffer", None, catalogue=catalogue),
                         "Fait une zone tampon. Terminée.")

    def test_user_text_is_masked(self):
        text = say("layout.export_pdf", {"title": "Carte de /home/camille/secret.gpkg"})
        self.assertNotIn("/home", text)


class DetailTest(unittest.TestCase):
    """Texte affiché au clic : ligne du journal (mode expert ou plan) ou étape du plan."""

    def setUp(self):
        import agentview  # noqa: E402
        import runlog  # noqa: E402

        self.agentview = agentview
        self.runlog = runlog

    def test_expert_line_shows_the_command_sentence(self):
        entry = self.runlog.Entry("analysis.buffer", "analysis.buffer", "14:02", params=BUFFER)
        entry.status = self.runlog.DONE
        entry.result = BUFFER_OUT
        self.assertEqual(
            summary.detail(entry, entry.label, "fr", qgis_name),
            "Zone tampon de 500 m autour de Gares : nouvelle couche Tampon, 8 entités.",
        )

    def test_pending_and_cancelled_steps_show_label_and_status(self):
        step = self.agentview.Step(2, "analysis.buffer", BUFFER)
        step.result = BUFFER_OUT  # jamais montré tant que l'étape n'est pas terminée
        for status in (self.agentview.PENDING, self.agentview.CANCELLED):
            step.status = status
            text = summary.detail(step, "2. Tampon", "fr", qgis_name)
            self.assertEqual(text, "2. Tampon : %s." % texts.tr("fr", status))
            self.assertNotIn("8", text)

    def test_failed_step_shows_its_error(self):
        step = self.agentview.Step(3, "analysis.intersect", {})
        step.status = self.agentview.ERROR
        self.assertEqual(
            summary.detail(step, "3. X", "fr", error_text="Étape 3 en erreur"), "Étape 3 en erreur"
        )
        self.assertEqual(
            summary.detail(step, "3. X", "en"), "3. X: %s." % texts.tr("en", "error")
        )

    def test_finished_core_step_without_result_uses_parameters(self):
        step = self.agentview.Step(1, "analysis.buffer", BUFFER)
        step.status = self.agentview.DONE
        self.assertEqual(
            summary.detail(step, "1. X", "fr", qgis_name), "Zone tampon de 500 m autour de Gares."
        )

    def test_running_line_has_no_double_punctuation(self):
        entry = self.runlog.Entry("analysis.buffer", "analysis.buffer", "14:02", params=BUFFER)
        self.assertEqual(summary.detail(entry, "analysis.buffer", "fr"), "analysis.buffer : En cours.")
        self.assertEqual(summary.detail(entry, "analysis.buffer", "en"), "analysis.buffer: Running.")


class ReviewFixesTest(unittest.TestCase):
    def test_truncated_zones_give_no_busiest_zone(self):
        params = {"layer_id": "parcelles_2", "points_layer_id": "gares_1"}
        out = {"name": "Décompte", "feature_count": 300,
               "rows": [{"label": "B", "values": {"count": {"value": 4, "unit": "points"}}}],
               "truncated": True}
        text = say("analysis.count_points_in_polygon", params, out)
        self.assertNotIn("fournie", text)
        self.assertTrue(text.endswith("nouvelle couche Décompte, 300 entités."))

    def test_numbers_are_not_rounded(self):
        params = {"layer_id": "gares_1", "distance": {"value": 12345.75, "unit": "m"}}
        self.assertEqual(say("analysis.buffer", params), "Zone tampon de 12345,75 m autour de Gares.")
        self.assertEqual(say("analysis.buffer", params, lang="en"), "Buffer of 12345.75 m around Gares.")
        big = {"layer_id": "gares_1", "distance": {"value": 1234567.5, "unit": "m"}}
        self.assertIn("1234567,5 m", say("analysis.buffer", big))


CATALOGUE_MD = os.path.join(
    HERE, "..", "..", "_bmad-output", "initiative-cassini-mvp", "spec-cassini-mvp",
    "catalogue-des-commandes.md",
)
L93 = {"x": 945000.0, "y": 6540000.0, "epsg": 2154}
WGS = {"x": 2.35, "y": 48.85, "epsg": 4326}
DEM = "C:/donnees/annecy/mnt-74-25m.tif"

# Paramètres et résultat d'exemple de chaque commande `faite` du catalogue : la phrase
# avant résultat (libellé d'étape) et la phrase après résultat doivent toutes deux exister.
SAMPLES = {
    "system.about": ({}, {"core_version": "0.1.0", "protocol_version": 1}),
    "model.list": ({}, {"models": [{"name": "qwen"}]}),
    "project.inventory": ({}, {"layers": [{"id": "gares_1"}, {"id": "parcelles_2"}]}),
    "layer.add": ({"path": "C:/d/gares.gpkg"}, {"layer_id": "gares_1", "name": "Gares"}),
    "layer.describe": ({"layer_id": "gares_1"},
                       {"name": "Gares", "feature_count": 3, "fields": ["nom"], "geometry": "Point"}),
    "layer.open_raster": ({"path": DEM}, {"layer_id": "mnt_1", "name": "mnt-74-25m"}),
    "layer.open_vector": ({"path": "C:/d/routes.shp"},
                          {"layer_id": "routes_1", "name": "routes", "crs": "EPSG:2154"}),
    "analysis.buffer": (BUFFER, BUFFER_OUT),
    "analysis.intersect": ({"layer_id": "parcelles_2", "overlay_layer_id": "tampon_3"},
                           {"layer_id": "x_4", "name": "Intersection", "feature_count": 2}),
    "analysis.difference": ({"layer_id": "parcelles_2", "overlay_layer_id": "tampon_3"},
                            {"layer_id": "x_5", "name": "Différence", "feature_count": 0}),
    "analysis.select_by_attribute": (
        {"layer_id": "parcelles_2", "field": "zone", "operator": "eq", "value": "U"},
        {"layer_id": "x_5", "name": "Sélection", "feature_count": 12}),
    "analysis.count_points_in_polygon": ({"layer_id": "parcelles_2", "points_layer_id": "gares_1"},
                                          {"name": "Décompte", "feature_count": 4, "rows": [],
                                           "truncated": False}),
    "analysis.dissolve": ({"layer_id": "parcelles_2", "fields": ["zone"]},
                          {"layer_id": "d_7", "name": "Fusion", "feature_count": 2, "crs": "EPSG:2154"}),
    "raster.zonal_statistics": ({"raster": DEM, "layer_id": "parcelles_2"},
                                {"layer_id": "alt_9", "name": "Altitudes", "feature_count": 2, "crs": "EPSG:2154",
                                 "rows": [], "truncated": False}),
    "geocode.ban": ({"addresses": "adresses.csv", "ban": "ban/adresses-74.csv", "address_field": "adresse"},
                    {"path": "3-geocode.ban.csv", "crs": "EPSG:4326", "x_field": "lon", "y_field": "lat",
                     "matched_count": 7, "unmatched_count": 2}),
    "raster.contour": ({"raster": DEM, "interval": {"value": 5, "unit": "m"}},
                       {"layer_id": "c_9", "name": "Courbes", "feature_count": 21, "crs": "EPSG:2154"}),
    "raster.align": ({"raster": DEM, "reference": "dem/mnt.tif", "resampling": "bilinear"},
                      {"file": "C:/d/1-raster.align.tif"}),
    "raster.polygonize": ({"raster": DEM},
                          {"layer_id": "p_9", "name": "Zones", "feature_count": 4, "crs": "EPSG:2154"}),
    "analysis.join_table": ({"layer_id": "parcelles_2", "table_layer_id": "prix_4", "field": "id",
                             "table_field": "id"},
                            {"layer_id": "j_8", "name": "Jointure", "feature_count": 4, "crs": "EPSG:2154",
                             "unmatched_count": 0}),
    "analysis.nearest": ({"layer_id": "parcelles_2", "target_layer_id": "gares_1"},
                         {"layer_id": "v_6", "name": "Voisin", "feature_count": 4, "crs": "EPSG:2154",
                          "distance_field": "distance", "unit": "m", "unmatched_count": 0}),
    "analysis.statistics_by_category": ({"layer_id": "parcelles_2", "category_field": "zonage"},
        {"file": "C:/d/3-analysis.statistics_by_category.csv",
         "rows": [{"label": "U", "values": {"count": {"value": 5, "unit": "entités"}}},
                  {"label": "N", "values": {"count": {"value": 3, "unit": "entités"}}}],
         "truncated": False}),
    "analysis.distance_matrix": ({"layer_id": "parcelles_2", "label_field": "nom", "target_layer_id": "gares_1",
                                  "target_label_field": "nom"},
        {"file": "C:/d/3-analysis.distance_matrix.csv", "pair_count": 2,
         "rows": [{"label": "A → G1", "values": {"distance": {"value": 120.0, "unit": "m"}}},
                  {"label": "B → G1", "values": {"distance": {"value": 15.0, "unit": "m"}}}],
         "truncated": False}),
    "analysis.sum_line_lengths": ({"layer_id": "communes_2", "lines_layer_id": "routes_1"},
        {"layer_id": "l_7", "name": "Longueurs", "feature_count": 3, "crs": "EPSG:2154", "rows": [], "truncated": False}),
    "analysis.area": ({"layer_id": "parcelles_2", "unit": "m2"},
                      {"layer_id": "s_5", "name": "Surface", "feature_count": 4, "crs": "EPSG:2154",
                       "field": "area_m2", "unit": "m2"}),
    "analysis.isochrone": ({"layer_id": "routes_1", "duration": {"value": 10, "unit": "min"},
                            "mode": "walk"},
                           {"layer_id": "iso_1", "name": "Isochrone", "feature_count": 1}),
    "network.shortest_path": ({"layer_id": "routes_1", "mode": "walk"},
                              {"layer_id": "chemin_1", "name": "Chemin", "feature_count": 1,
                               "crs": "EPSG:2154", "length": {"value": 600.0, "unit": "m"},
                               "duration": {"value": 432.0, "unit": "s"}}),
    "network.prepare": ({"layer_id": "chemins_1", "tolerance": {"value": 1.0, "unit": "m"}},
                        {"layer_id": "reseau_1", "name": "Réseau", "feature_count": 12, "crs": "EPSG:2154"}),
    "layout.export_pdf": ({"title": "Gares"}, {"file": "C:/d/gares.pdf", "page_count": 1}),
    "layout.export_atlas": ({"title": "Atlas", "coverage_layer_id": "parcelles_2"},
                            {"file": "C:/d/atlas.pdf", "page_count": 3, "skipped_layers": []}),
    "terrain.slope": ({"dem": DEM, "unit": "percent"},
                      {"file": "C:/d/pente.tif", "unit": "percent", "min": 0.0, "max": 152.34,
                       "nodata_cells": 0}),
    "terrain.viewshed": ({"dem": DEM, "observer": L93},
                         {"file": "C:/d/vue.tif", "visible_cells": 1200, "hidden_cells": 800,
                          "nodata_cells": 0}),
    "terrain.line_of_sight": ({"dem": DEM, "observer": L93, "target": L93},
                              {"visible": False, "unit": "m", "distance": 2500.0,
                               "obstruction_distance": 830.0, "profile": [],
                               "profile_step": 25.0, "nodata_samples": 0}),
    "coord.convert": ({"point": WGS, "to": ["mgrs"]}, {"mgrs": "31UDQ5248011718"}),
    "geo.distance_azimuth": ({"from": WGS, "to": WGS},
                             {"distance": {"value": 1200, "unit": "m"},
                              "azimuth": {"value": 45, "unit": "deg"},
                              "back_azimuth": {"value": 225, "unit": "deg"}}),
    "geo.destination_point": ({"from": WGS, "azimuth": {"value": 90, "unit": "deg"},
                               "distance": {"value": 1, "unit": "km"}},
                              {"point": WGS}),
    "geo.bearing_intersection": ({"first": WGS, "first_azimuth": {"value": 10, "unit": "deg"},
                                  "second": WGS, "second_azimuth": {"value": 80, "unit": "deg"}},
                                 {"point": WGS, "distance_from_first": {"value": 500, "unit": "m"},
                                  "distance_from_second": {"value": 700, "unit": "m"}}),
    "data.transform_point": ({"point": WGS, "target_epsg": 2154},
                             {"point": {"x": 652000.0, "y": 6862000.0, "epsg": 2154}}),
    "data.reproject": ({"layer_id": "gares_1", "target_epsg": 2154},
                       {"layer_id": "gares_2", "name": "Gares 2154", "feature_count": 3}),
    "data.convert_raster": ({"raster": "C:/d/mnt.asc", "assign_epsg": 2154},
                            {"file": "C:/d/1-data.convert_raster.tif", "epsg": 2154}),
    "data.convert": ({"layer_id": "gares_1", "format": "shp"},
                     {"file": "C:/d/3-data.convert.shp", "format": "shp", "feature_count": 3}),
    "raster.reproject_work": ({"raster": "C:/donnees/annecy/mnt-4326.tif", "work_epsg": 32632},
                              {"file": "C:/d/1-raster.reproject_work.tif", "epsg": 32632}),
    "layer.remove": ({"layer_id": "gares_1"}, {"layer_id": "gares_1"}),
    "terrain.aspect": ({"dem": DEM}, {"file": "C:/d/expo.tif", "flat_cells": 12,
                                      "nodata_cells": 0}),
    "terrain.hillshade": ({"dem": DEM}, {"file": "C:/d/ombrage.tif", "nodata_cells": 0}),
    "terrain.viewshed_cumulative": ({"dem": DEM, "observers": [L93, L93]},
                                    {"file": "C:/d/cumul.tif", "observer_count": 2,
                                     "max_count": 2, "visible_cells": 3000, "nodata_cells": 0}),
    "terrain.peaks": ({"dem": DEM}, {"file": "C:/d/sommets.geojson", "feature_count": 2,
                                     "peaks": [{"point": L93, "elevation": 2351.5,
                                                "prominence": 120.0}],
                                     "truncated": False, "unit": "m"}),
    "raster.reclassify": ({"raster": "C:/d/pente.tif", "classes": [{"max": 10, "value": 1},
                                                                   {"min": 10, "value": 2}]},
                          {"file": "C:/d/classes.tif", "counts": [], "nodata_cells": 0}),
    "raster.weighted_overlay": ({"criteria": [{"raster": "C:/d/a.tif", "weight": 0.5},
                                              {"raster": "C:/d/b.tif", "weight": 0.5}]},
                                {"file": "C:/d/aptitude.tif", "min": 1.0, "max": 4.5,
                                 "nodata_cells": 0}),
    "terrain.cost_distance": ({"cost": "C:/d/cout.tif", "sources": [L93]},
                              {"file": "C:/d/cumul-cout.tif", "max": 900.0,
                               "reachable_cells": 2500, "unreachable_cells": 0}),
    "terrain.least_cost_path": ({"cost": "C:/d/cout.tif", "start": L93, "end": L93},
                                {"file": "C:/d/chemin.geojson", "feature_count": 1,
                                 "total_cost": 412.25, "length": {"value": 1830.0, "unit": "m"}}),
    "map.topographic_style": ({}, {"styled": [{"layer_id": "mnt_1", "theme": "relief"}],
                                   "unchanged": [], "groups": []}),
    "map.graduated_style": ({"layer_id": "parcelles_2", "field": "surface"},
                            {"layer_id": "parcelles_2", "field": "surface", "class_count": 5}),
    "layer.set_style": ({"layer_id": "gares_1", "style": {"kind": "single"}},
                        {"layer_id": "gares_1"}),
    "layer.arrange": ({"groups": [{"name": "Relief", "layers": ["mnt_1"]}]},
                      {"group_count": 1, "layer_count": 1}),
}


def done_commands():
    """Ids des commandes au statut `faite` du catalogue (fiches ```json fiche```)."""
    import json
    import re

    with open(CATALOGUE_MD, encoding="utf-8") as f:
        text = f.read()
    ids = []
    for block in re.findall(r"```json fiche\n(.*?)```", text, re.S):
        sheet = json.loads(block)
        if sheet.get("status") == "faite":
            ids.append(sheet["id"])
    return ids


class CatalogueCompletenessTest(unittest.TestCase):
    """Chaque commande `faite` a sa phrase FR et EN, avant et après résultat."""

    def test_every_done_command_has_its_sentences(self):
        ids = done_commands()
        self.assertGreater(len(ids), 30)  # le catalogue a bien été lu
        for command in ids:
            with self.subTest(command=command):
                self.assertIn(command, SAMPLES, "exemple manquant dans SAMPLES")
                self.assertIn(command, summary._SENTENCES, "phrase manquante dans summary")
                params, result = SAMPLES[command]
                seen = {}
                for lang in ("fr", "en"):
                    before = summary.label(command, params, lang, qgis_name)
                    after = say(command, params, result, lang=lang)
                    self.assertNotEqual(before, command)  # pas le repli sur l'id
                    self.assertFalse(before.endswith("."), before)
                    for done in ("Terminée", "Done"):
                        self.assertNotIn(done, after)
                    self.assertNotEqual(after, before + ".", "pas de phrase après résultat")
                    self.assertNotIn("C:/", before + after)  # aucun chemin (AD-9)
                    seen[lang] = (before, after)
                self.assertNotEqual(seen["fr"], seen["en"])


class LabelTest(unittest.TestCase):
    """Libellé d'une étape : la phrase avant résultat, ou un repli court."""

    DESCRIPTION = [{
        "id": "terrain.slope",
        "description_fr": "Pente d'un MNT : calcule la pente de chaque cellule d'un modèle "
                          "numérique d'élévation (fichier GeoTIFF désigné par `dem`, chemin "
                          "de fichier MNT recopié de l'inventaire, pas un id de couche).",
        "description_en": "DEM slope: computes the slope of each cell (GeoTIFF file given by "
                          "`dem`, a DEM file path copied from the inventory).",
    }]

    def test_slope_plan_and_result_never_show_the_registry_description(self):
        params = {"dem": DEM, "unit": "percent"}
        result = SAMPLES["terrain.slope"][1]
        self.assertEqual(summary.label("terrain.slope", params, "fr"),
                         "Pente de mnt-74-25m en pourcentage")
        after = say("terrain.slope", params, result, catalogue=self.DESCRIPTION)
        self.assertEqual(
            after, "Pente de mnt-74-25m en pourcentage : fichier pente.tif, de 0 à 152,3 %.")
        self.assertEqual(
            say("terrain.slope", params, result, lang="en"),
            "Slope of mnt-74-25m in percent: file pente.tif, from 0 to 152.3 %.")
        for text in (after, summary.label("terrain.slope", params, "fr")):
            self.assertNotIn("GeoTIFF", text)
            self.assertNotIn("inventaire", text)

    def test_unreadable_parameters_give_the_short_title(self):
        for params in (None, {}, {"dem": DEM, "unit": "radians"}, {"dem": 3, "unit": "percent"}):
            self.assertEqual(
                summary.label("terrain.slope", params, "fr", catalogue=self.DESCRIPTION),
                "Pente d'un MNT")
            self.assertEqual(
                say("terrain.slope", params, catalogue=self.DESCRIPTION), "Pente d'un MNT. Terminée.")
        self.assertEqual(
            summary.label("terrain.slope", None, "en", catalogue=self.DESCRIPTION), "DEM slope")

    def test_unknown_command_gives_its_title_or_its_id(self):
        catalogue = [{"id": "x.new", "description_fr": "Nouvelle chose. Elle fait beaucoup."}]
        self.assertEqual(summary.label("x.new", {}, "fr", catalogue=catalogue), "Nouvelle chose")
        self.assertEqual(summary.label("x.other", {}, "fr", catalogue=catalogue), "x.other")
        self.assertEqual(summary.label(None, {}, "fr"), "?")

    def test_a_long_first_sentence_is_cut_at_a_word(self):
        catalogue = [{"id": "x.long", "description_fr": "mot " * 60}]
        title = summary.short_title("x.long", catalogue, "fr")
        self.assertTrue(title.endswith("…"))
        self.assertLessEqual(len(title), 81)
        self.assertNotIn("  ", title)

    def test_a_raster_from_an_earlier_step_reads_as_that_step(self):
        params = {"raster": "step:1.file", "classes": [{"value": 1}]}
        self.assertEqual(summary.label("raster.reclassify", params, "fr"),
                         "Reclassement du résultat de l'étape 1 en 1 classe")

    # Clés « après résultat » (au passé ou au bilan) : jamais dans le libellé d'une étape proposée.
    AFTER_KEYS = {
        "about_result", "sum_layer_added", "sum_opened_raster", "sum_export_pdf",
        "sum_reproject", "sum_converted", "sum_transformed_point", "sum_geo_measured",
        "sum_geo_reached", "sum_geo_intersected", "sum_topo_styled", "sum_style_set",
        "sum_arranged", "sum_out_layer", "sum_file", "sum_peaks_found", "sum_path_found",
        "sum_data_convert", "sum_data_convert_file",
    }

    def test_no_label_uses_an_after_result_key(self):
        used = []
        real = summary.texts.tr

        def spy(lang, key, **values):
            used.append(key)
            return real(lang, key, **values)

        summary.texts.tr = spy
        try:
            for command, (params, _) in SAMPLES.items():
                for lang in ("fr", "en"):
                    del used[:]
                    summary.label(command, params, lang, qgis_name)
                    with self.subTest(command=command, lang=lang):
                        self.assertFalse(self.AFTER_KEYS & set(used), used)
        finally:
            summary.texts.tr = real

    def test_real_registry_descriptions_give_clean_titles(self):
        import re

        core = os.path.join(HERE, "..", "..", "core", "src", "commands")
        string = r'"((?:[^"\\]|\\.)*)"'
        for command in ("coord.convert", "terrain.cost_distance", "terrain.least_cost_path"):
            with open(os.path.join(core, command.replace(".", "_") + ".rs"), encoding="utf-8") as f:
                source = f.read()
            found = re.search(
                r"CommandSpec::new::<[^>]*>\(\s*\"%s\",\s*%s,\s*%s" % (
                    re.escape(command), string, string), source)
            self.assertIsNotNone(found, command)
            catalogue = [{"id": command, "description_fr": found.group(1),
                          "description_en": found.group(2)}]
            for lang in ("fr", "en"):
                title = summary.short_title(command, catalogue, lang)
                with self.subTest(command=command, lang=lang, title=title):
                    self.assertNotIn("(", title)
                    self.assertNotIn("`", title)
                    self.assertFalse(title.rstrip("…").endswith("EPSG"), title)
                    self.assertGreater(len(title), 5)
                    self.assertNotIn("…. ", summary.fallback(command, lang, catalogue))

    def test_a_cut_title_gives_a_single_period_before_done(self):
        catalogue = [{"id": "x.long", "description_fr": "mot " * 60}]
        text = summary.fallback("x.long", "fr", catalogue)
        self.assertTrue(text.endswith("mot. Terminée."), text)

    def test_contraction_only_touches_the_step_reference(self):
        names = {"t_1": "de le test", "a_1": "à le bord"}.get
        params = {"layer_id": "t_1", "distance": {"value": 5, "unit": "m"}}
        self.assertEqual(summary.label("analysis.buffer", params, "fr", names),
                         "Zone tampon de 5 m autour de de le test")
        self.assertEqual(
            summary.label("analysis.intersect", {"layer_id": "a_1", "overlay_layer_id": "t_1"},
                          "fr", names),
            "Intersection de à le bord avec de le test")
        self.assertEqual(
            summary.label("layout.export_pdf", {"title": "Vue de le test"}, "fr"),
            "Export PDF de la carte « Vue de le test »")
        ref = {"layer_id": "step:1.layer_id", "distance": {"value": 5, "unit": "m"}}
        self.assertEqual(summary.label("analysis.buffer", ref, "fr"),
                         "Zone tampon de 5 m autour du résultat de l'étape 1")
        self.assertNotIn("\ue000", say("analysis.buffer", ref))

    def test_history_labels_use_the_parameters(self):
        import runlog

        history = [
            {"step": 1, "command": "terrain.slope", "params": {"dem": DEM, "unit": "percent"},
             "result": SAMPLES["terrain.slope"][1], "plan_step": 1},
            {"step": 2, "command": "terrain.slope",
             "params": {"truncated": True, "bytes": 900, "fingerprint": "ab"}, "plan_step": 2},
        ]
        log = runlog.RunLog.from_history(
            history,
            lambda c, p: summary.label(c, p, "fr", catalogue=self.DESCRIPTION),
        )
        self.assertEqual([e.label for e in log.entries],
                         ["1. Pente de mnt-74-25m en pourcentage", "2. Pente d'un MNT"])


if __name__ == "__main__":
    unittest.main()

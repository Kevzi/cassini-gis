"""Geste `layer.add` : ajoute au projet une couche issue d'un fichier de l'utilisateur.

Le noyau décide (chemin déjà résolu, AD-10) ; ce geste exécute seulement : il lit
l'extension du fichier, demande à QGIS d'ouvrir la couche en lecture seule, puis
rend son id, son SCR et si QGIS la reprojette. Le fichier n'est jamais modifié et
la couche garde son SCR : la reprojection est celle de QGIS (AD-19).

Une couche de polygones ne se pose pas en tête de l'arbre, où son aplat cacherait la
carte (bogue 3 du backlog) : elle est insérée juste au-dessus de la première couche dessinée
qui n'est ni de points, ni de lignes, ni sans géométrie (`surface_slot`), donc au-dessus des
rasters et des autres surfaces mais sous les lignes et les points, dans le groupe de cette
couche ; une surface déjà posée au-dessus de points ou de lignes (projet d'avant, choix de
l'utilisateur) n'y fait pas monter la nouvelle (bogue 7). Si le fichier n'apporte pas son propre style, le symbole par
défaut de QGIS est éclairci (`soft_fill`) : même teinte, remplissage à 25 % d'opacité,
contour opaque. C'est un rendu initial, comme le symbole au hasard que QGIS pose
déjà : le noyau le remplace quand il dicte `layer.set_style` ou `layer.arrange`. Les
couches de points, de lignes et les tableaux se posent en tête, comme avant. Un raster ouvert ne
se pose plus en tête, où il cacherait les vecteurs (bogue 23 du backlog) : il est inséré juste
au-dessus du premier raster dessiné sous les vecteurs, dans son groupe, ou en bas de la racine
s'il n'y en a pas (`raster_slot`) ; son rendu n'est pas touché.
La même règle (`place_vector`) range les sorties de polygones d'une analyse et les GeoJSON
écrits par le noyau (bogue 7 du backlog).

Le travail avance par un ordonnanceur (par défaut `QTimer.singleShot`), jamais par
une attente. L'accès à QGIS passe par un « fond » injectable : `QgisBackend` est
le seul endroit qui importe `qgis.core`, les tests mettent une doublure.
"""

import os
import re

try:  # `gestures` est importé à plat par les tests, en paquet par QGIS
    from .gestures import GestureError
except ImportError:  # pragma: no cover
    from gestures import GestureError

# Extension -> fournisseur de données (tous lus par OGR dans QGIS).
FORMATS = {
    ".gpkg": "ogr",
    ".shp": "ogr",
    ".geojson": "ogr",
    ".parquet": "ogr",
    ".csv": "delimitedtext",  # colonnes X/Y, lu par le fournisseur de texte délimité
}
RASTER_EXTENSIONS = (".tif", ".tiff")  # un MNT GeoTIFF, lu par GDAL dans QGIS
DEFAULT_X, DEFAULT_Y = "X", "Y"

UNSUPPORTED = "layer.unsupported_format"
INVALID = "layer.invalid_source"
UNKNOWN_CRS = "layer.unknown_crs"
INVALID_CRS = "layer.invalid_crs"
INVALID_COLUMN = "layer.invalid_column"
ONE_INPUT = "layer.one_input"
CRS_CONFLICT = "layer.crs_conflict"
CANCELLED = "qgis.cancelled"
CRS_FORMAT = re.compile(r"^EPSG:[0-9]+$")

# Genres de couche dessinée que la nouvelle surface laisse au-dessus d'elle.
ABOVE_SURFACES = ("point", "line", "none")
SOFT_FILL_ALPHA = 64  # remplissage à 25 % d'opacité : la carte se voit au travers
SOFT_STROKE_MM = 0.5


def surface_slot(kinds):
    """Rang où insérer une couche de polygones parmi les couches de l'arbre, de haut en bas.

    `kinds` donne le genre de chaque couche (`point`, `line`, `none` pour un tableau sans
    géométrie ou une couche non dessinée, `polygon`, `raster`, `other`). Rend l'index de la
    première couche qui n'est ni de points, ni de lignes, ni sans géométrie : la nouvelle couche
    se pose juste au-dessus. Une surface posée au-dessus d'une couche de points ou de lignes
    (projet d'avant, choix de l'utilisateur) est passée : elle ne fait pas monter la nouvelle
    au-dessus des points et des lignes (bogue 7) ; un raster en tête reste, lui, une référence,
    sinon la nouvelle passerait dessous, invisible. Rend `len(kinds)` s'il n'y en a aucune :
    elle va alors en bas."""
    lowest = max((i for i, kind in enumerate(kinds) if kind in ("point", "line")), default=-1)
    for index, kind in enumerate(kinds):
        if kind in ABOVE_SURFACES or (kind == "polygon" and index < lowest):
            continue
        return index
    return len(kinds)


def raster_slot(kinds):
    """Rang où insérer un raster ouvert parmi les couches de l'arbre, de haut en bas (bogue 23).

    `kinds` suit `surface_slot` ; un raster décoché compte comme `none`. Rend l'index du premier
    `raster` posé sous la dernière couche vecteur dessinée (points, lignes ou polygones) : le
    nouveau se pose juste au-dessus, sous tous les vecteurs. Un raster posé au-dessus des vecteurs
    n'est pas une référence, sinon le nouveau les cacherait. Rend `len(kinds)` s'il n'y en a
    aucun : il va alors en bas."""
    last = max((i for i, kind in enumerate(kinds) if kind in ("point", "line", "polygon")), default=-1)
    return next((i for i, kind in enumerate(kinds) if kind == "raster" and i > last), len(kinds))


def soft_fill(rgba):
    """Couleurs d'un remplissage qui laisse voir la carte, tirées de la couleur `(r, g, b, a)`
    du symbole par défaut : `(remplissage, contour)`, même teinte, remplissage à
    `SOFT_FILL_ALPHA`, contour opaque."""
    r, g, b = rgba[0], rgba[1], rgba[2]
    return (r, g, b, SOFT_FILL_ALPHA), (r, g, b, 255)


def place_vector(backend, layer):
    """Ajoute au projet une couche vecteur à géométrie et rend son id : une couche de polygones
    est éclaircie (`soften`) et rangée avec les surfaces (`add_surface`), toute autre se pose en
    tête (`add`). Règle du bogue 3, partagée avec les sorties d'analyse (`analysis.py`) et les
    GeoJSON du noyau (`vector_output.py`) depuis le bogue 7. Un tableau n'y passe pas."""
    if backend.is_polygon(layer):
        backend.soften(layer)
        return backend.add_surface(layer)
    return backend.add(layer)


class QgisBackend:
    """Accès réel à QGIS. Seul ce type touche `qgis.core`."""

    def load(self, path, name, provider, csv=None):
        from qgis.core import QgsVectorLayer
        from qgis.PyQt.QtCore import QUrl

        source = path
        if csv is not None:  # URI du fournisseur delimitedtext
            url = QUrl.fromLocalFile(path)
            if csv.get("table"):
                # Tableau sans géométrie : aucun SCR, aucun type deviné (`detectTypes=no` : tous les
                # champs en texte, les zéros de tête d'un code INSEE sont conservés).
                url.setQuery("type=csv&delimiter=,;&detectTypes=no&geomType=none")
            else:
                # Le fournisseur décode lui-même les noms de colonnes ; le SCR est déjà validé.
                enc = lambda v: bytes(QUrl.toPercentEncoding(v)).decode("ascii")  # noqa: E731
                url.setQuery(
                    "type=csv&delimiter=,;&detectTypes=yes&geomType=point"
                    "&xField=%s&yField=%s&crs=%s" % (enc(csv["x"]), enc(csv["y"]), csv["crs"])
                )
            source = url.toString()
        options = QgsVectorLayer.LayerOptions()
        options.forceReadOnly = True  # ouverture en lecture seule, pas seulement l'édition
        layer = QgsVectorLayer(source, name, provider, options)
        if layer.isValid():
            layer.setReadOnly(True)  # jamais d'édition du fichier d'origine
        return layer

    def load_raster(self, path, name):
        """Ouvre un GeoTIFF par GDAL, en lecture. QGIS calcule les statistiques du raster à
        l'ouverture et GDAL les écrirait dans un `.aux.xml` à côté du fichier : GDAL n'est donc
        invité à ne pas écrire ce fichier (`GDAL_PAM_ENABLED=NO`) que le temps de l'ouverture,
        puis l'option est rendue telle quelle, sans toucher aux autres rasters de la session."""
        from qgis.core import QgsRasterLayer

        try:
            from osgeo import gdal
        except ImportError:  # pragma: no cover - GDAL accompagne toujours QGIS
            return QgsRasterLayer(path, name, "gdal")
        previous = gdal.GetConfigOption("GDAL_PAM_ENABLED")
        gdal.SetConfigOption("GDAL_PAM_ENABLED", "NO")
        try:
            layer = QgsRasterLayer(path, name, "gdal")
            if layer.isValid():  # lit tout ce que l'inventaire lira, pendant que l'option tient
                layer.width(), layer.height(), layer.crs()
            return layer
        finally:
            gdal.SetConfigOption("GDAL_PAM_ENABLED", previous)

    def is_valid(self, layer):
        return layer is not None and layer.isValid()

    def crs_of(self, layer):
        return layer.crs().authid()

    def assign_crs(self, layer, authid):
        """Donne un SCR à la couche en mémoire (le fichier n'est pas touché)."""
        from qgis.core import QgsCoordinateReferenceSystem

        crs = QgsCoordinateReferenceSystem(authid)
        if not crs.isValid():
            return ""
        layer.setCrs(crs)
        return layer.crs().authid()

    def project_crs(self):
        from qgis.core import QgsProject

        return QgsProject.instance().crs().authid()

    def add(self, layer):
        from qgis.core import QgsProject

        QgsProject.instance().addMapLayer(layer)
        return layer.id()

    def is_polygon(self, layer):
        from qgis.core import Qgis

        return layer.geometryType() == Qgis.GeometryType.Polygon

    @staticmethod
    def _kind(node):
        """Genre de la couche du nœud ; une couche décochée ou absente n'est pas dessinée et
        compte comme un tableau (`none`) : la nouvelle surface passe sous elle."""
        from qgis.core import Qgis, QgsVectorLayer

        layer = node.layer()
        if layer is None or not node.isVisible():
            return "none"
        if not isinstance(layer, QgsVectorLayer):
            return "raster" if layer.type() == Qgis.LayerType.Raster else "other"
        return {
            Qgis.GeometryType.Point: "point",
            Qgis.GeometryType.Line: "line",
            Qgis.GeometryType.Polygon: "polygon",
            Qgis.GeometryType.Null: "none",
            Qgis.GeometryType.Unknown: "none",
        }.get(layer.geometryType(), "other")

    def add_surface(self, layer):
        """Ajoute la couche juste au-dessus de la première surface ou du premier raster de l'arbre
        (`surface_slot`),
        dans le groupe de celle-ci ; en bas de la racine s'il n'y en a aucune."""
        return self._insert(layer, surface_slot)

    def add_raster(self, layer):
        """Ajoute un raster juste au-dessus du premier raster dessiné sous les vecteurs
        (`raster_slot`), dans le groupe de celui-ci ; en bas de la racine s'il n'y en a aucun (bogue 23)."""
        return self._insert(layer, raster_slot)

    def _insert(self, layer, rule):
        """Ajoute la couche au rang que `rule` tire des genres de l'arbre, de haut en bas."""
        from qgis.core import QgsLayerTree, QgsProject

        project = QgsProject.instance()
        root = project.layerTreeRoot()
        nodes = root.findLayers()
        slot = rule([self._kind(node) for node in nodes])
        project.addMapLayer(layer, False)  # pas d'insertion automatique en tête
        if slot < len(nodes):
            below = nodes[slot]
            parent = below.parent()
            index = next(
                i for i, child in enumerate(parent.children())
                if QgsLayerTree.isLayer(child) and child.layerId() == below.layerId()
            )
            parent.insertLayer(index, layer)
        else:
            root.insertLayer(len(root.children()), layer)
        return layer.id()

    def soften(self, layer):
        """Éclaircit le symbole par défaut de QGIS ; un style propre au fichier (style par défaut
        d'un GeoPackage, `.qml` à côté) est gardé tel quel. Rend vrai si le symbole a changé.
        Un symbole par défaut d'une autre forme qu'un remplissage simple (dégradé, motif,
        plusieurs couches de symbole, réglés dans les préférences de QGIS) n'est pas retouché
        couche par couche : tout le symbole passe à la même opacité."""
        _message, own_style = layer.loadDefaultStyle()
        if own_style:
            return False
        return self.soften_symbol(layer)

    @staticmethod
    def soften_symbol(layer):
        """Retouche de `soften` sur le symbole en place, sans relire le style du fichier ; le
        clone éclairci d'une sortie opaque à l'export PDF la reprend aussi (bogue 23). Rend vrai
        si le symbole a changé."""
        from qgis.core import Qgis, QgsSimpleFillSymbolLayer, QgsSingleSymbolRenderer
        from qgis.PyQt.QtGui import QColor

        renderer = layer.renderer()
        if not isinstance(renderer, QgsSingleSymbolRenderer):
            return False
        symbol = renderer.symbol()
        if symbol is None or symbol.symbolLayerCount() == 0:
            return False
        color = symbol.color()
        fill, stroke = soft_fill((color.red(), color.green(), color.blue(), color.alpha()))
        fill_layer = symbol.symbolLayer(0)
        if symbol.symbolLayerCount() == 1 and isinstance(fill_layer, QgsSimpleFillSymbolLayer):
            fill_layer.setFillColor(QColor(*fill))
            fill_layer.setStrokeColor(QColor(*stroke))
            fill_layer.setStrokeWidth(SOFT_STROKE_MM)
            fill_layer.setStrokeWidthUnit(Qgis.RenderUnit.Millimeters)
        else:
            symbol.setOpacity(SOFT_FILL_ALPHA / 255)
        layer.triggerRepaint()
        return True

    def name_of(self, layer):
        return layer.name()


def _singleshot(fn):
    from qgis.PyQt.QtCore import QTimer

    QTimer.singleShot(0, fn)


class LayerAddGesture:
    def __init__(self, backend=None, schedule=None):
        self._backend = backend if backend is not None else QgisBackend()
        self._schedule = schedule if schedule is not None else _singleshot
        self._done = None
        self._params = None
        self._cancelled = False

    def start(self, params, done):
        self._done = done
        self._params = params
        self._schedule(self._run)

    def cancel(self):
        self._cancelled = True
        self._finish(error=GestureError(CANCELLED, "Geste annulé."))

    def _run(self):
        if self._done is None:  # déjà soldé (annulation)
            return
        try:
            self._finish(result=self._open())
        except GestureError as exc:
            self._finish(error=exc)
        except Exception:  # un ordre sans réponse bloquerait le noyau
            self._finish(error=GestureError("qgis.gesture_failed", "Échec inattendu de l'ouverture."))

    def _open(self):
        params = self._params or {}
        path, table, raster = params.get("path"), params.get("table"), params.get("raster")
        if sum(v is not None for v in (path, table, raster)) != 1:
            raise GestureError(
                ONE_INPUT,
                "Donnez exactement un de path (couche), table (tableau sans géométrie) et raster (MNT GeoTIFF).",
            )
        is_table = table is not None
        is_raster = raster is not None
        path = table if is_table else raster if is_raster else path
        if not isinstance(path, str) or not path:
            raise GestureError(INVALID, "Aucun fichier à ouvrir.")
        name = os.path.basename(path)
        if is_raster:
            return self._open_raster(path, name)
        provider = FORMATS.get(os.path.splitext(name)[1].lower())
        if is_table and provider != "delimitedtext":
            raise GestureError(
                UNSUPPORTED,
                "Un tableau est un fichier .csv : %s n'en est pas un." % (os.path.splitext(name)[1] or "sans extension"),
            )
        if provider is None:
            raise GestureError(
                UNSUPPORTED,
                "Format non pris en charge : %s (attendu .gpkg, .shp, .geojson, .csv ou .parquet)."
                % (os.path.splitext(name)[1] or "sans extension"),
            )
        backend = self._backend
        csv = None
        if is_table:  # sans géométrie : ni crs, ni colonnes X/Y
            self._refuse_coordinate_options()
            csv = {"table": True}
        elif provider == "delimitedtext":  # un CSV ne porte aucun SCR : il doit être donné
            csv = self._csv_options()
        # Message sans chemin absolu : seul le nom du fichier est cité.
        layer = backend.load(path, os.path.splitext(name)[0], provider, csv)
        if not backend.is_valid(layer):
            raise GestureError(INVALID, "Le fichier « %s » n'est pas lisible." % name)
        if self._cancelled:
            raise GestureError(CANCELLED, "Geste annulé.")
        source_crs = "" if is_table else self._resolve_crs(layer)  # un tableau n'a pas de SCR
        project_crs = backend.project_crs()
        # Une surface se range avec les surfaces et laisse voir la carte (bogue 3).
        layer_id = backend.add(layer) if is_table else place_vector(backend, layer)
        return {
            "kind": "vector",
            "layer_id": layer_id,
            "name": backend.name_of(layer),
            "source_crs": source_crs,
            "project_crs": project_crs,
            "reprojected": bool(source_crs) and source_crs != project_crs,
        }

    def _open_raster(self, path, name):
        """Ouvre un MNT GeoTIFF : `.tif`/`.tiff` seulement, SCR du fichier ou donné (AD-19)."""
        ext = os.path.splitext(name)[1].lower()
        if ext not in RASTER_EXTENSIONS:
            raise GestureError(
                UNSUPPORTED,
                "Format raster non pris en charge : %s (attendu .tif ou .tiff)." % (ext or "sans extension"),
            )
        params = self._params or {}
        for key in ("x_field", "y_field"):
            if params.get(key) is not None:
                raise GestureError(ONE_INPUT, "Un raster n'a ni x_field, ni y_field : retirez %s." % key)
        backend = self._backend
        layer = backend.load_raster(path, os.path.splitext(name)[0])
        if not backend.is_valid(layer):
            raise GestureError(INVALID, "Le fichier « %s » n'est pas lisible." % name)
        if self._cancelled:
            raise GestureError(CANCELLED, "Geste annulé.")
        source_crs = self._resolve_crs(layer)
        project_crs = backend.project_crs()
        # Rangé avec les rasters, sous les vecteurs, rendu inchangé (bogue 23).
        layer_id = backend.add_raster(layer)
        return {
            "kind": "raster",
            "layer_id": layer_id,
            "name": backend.name_of(layer),
            "source_crs": source_crs,
            "project_crs": project_crs,
            "reprojected": source_crs != project_crs,
        }

    def _refuse_coordinate_options(self):
        params = self._params or {}
        for key in ("crs", "x_field", "y_field"):
            if params.get(key) is not None:
                raise GestureError(
                    ONE_INPUT, "Un tableau sans géométrie n'a ni crs, ni x_field, ni y_field : retirez %s." % key
                )

    def _csv_options(self):
        params = self._params or {}
        asked = params.get("crs")
        if asked is None:
            raise GestureError(
                UNKNOWN_CRS,
                "Un CSV n'indique pas son système de coordonnées : "
                "ajoutez le paramètre crs (ex. EPSG:2154).",
            )
        if not (isinstance(asked, str) and CRS_FORMAT.match(asked)):
            raise GestureError(INVALID_CRS, "SCR invalide : attendu un code comme EPSG:2154.")
        fields = []
        for key, default in (("x_field", DEFAULT_X), ("y_field", DEFAULT_Y)):
            value = params.get(key, default)
            if not isinstance(value, str) or not value.strip():
                raise GestureError(INVALID_COLUMN, "Nom de colonne invalide pour %s." % key)
            fields.append(value)
        return {"x": fields[0], "y": fields[1], "crs": asked}

    def _resolve_crs(self, layer):
        """SCR explicite de la couche : celui du fichier, ou celui demandé (AD-19)."""
        asked = (self._params or {}).get("crs")
        if asked is not None and not (isinstance(asked, str) and CRS_FORMAT.match(asked)):
            raise GestureError(INVALID_CRS, "SCR invalide : attendu un code comme EPSG:2154.")
        found = self._backend.crs_of(layer)
        if found:
            if asked is not None and asked != found:
                raise GestureError(
                    CRS_CONFLICT,
                    "Le fichier est en %s, pas en %s : retirez le paramètre crs." % (found, asked),
                )
            return found
        if asked is None:
            raise GestureError(
                UNKNOWN_CRS,
                "Le fichier n'indique pas son système de coordonnées : "
                "ajoutez le paramètre crs (ex. EPSG:2154).",
            )
        assigned = self._backend.assign_crs(layer, asked)
        if not assigned:
            raise GestureError(INVALID_CRS, "SCR inconnu de QGIS : %s." % asked)
        return assigned

    def _finish(self, result=None, error=None):
        done, self._done = self._done, None
        if done is not None:
            done(result=result, error=error)

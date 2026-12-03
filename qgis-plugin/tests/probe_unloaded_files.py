"""Sonde manuelle sous le vrai QGIS : les fichiers posés à côté du projet (bug 11).

À lancer avec le Python de QGIS (pas par `unittest` : le nom ne commence pas par `test`),
plateforme offscreen :

    set QT_QPA_PLATFORM=offscreen
    "C:\\Program Files\\QGIS 3.44.15\\bin\\python-qgis-ltr.bat" qgis-plugin/tests/probe_unloaded_files.py [dossier]

Dans `dossier` (absent ou vide, jamais vidé par la sonde ; par défaut un dossier temporaire),
gardé à la fin pour la commande qui suit, un projet
`projet.qgz` avec une couche ouverte (`communes.gpkg`), un GeoPackage non ouvert
(`donnees/limites_cantons.gpkg`) et un résultat dans le dossier de travail
(`projet.cassini/1-analysis.buffer.gpkg`). La sonde lit l'inventaire brut par le geste de
l'extension (`project.inventory`), vérifie qu'il ne porte aucun fichier non ouvert (l'extension
ne parcourt pas le disque, elle n'a pas changé) et l'écrit dans `inventaire.json`. Elle imprime
ensuite la commande qui montre la vue du modèle, faite par le noyau :

    cargo run -p cassini-core --example vue_du_modele -- <dossier>/inventaire.json <dossier>/projet.qgz "Ajoute les limites des cantons"

La vue attendue porte `{"path": "donnees/limites_cantons.gpkg", "kind": "vector"}` dans
`unloaded_files`, ni `communes.gpkg` ni le résultat, et aucun chemin absolu. Aucune donnée hors
dépôt n'est utilisée.
"""

import json
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "qgis-plugin", "cassini_qgis"))

from qgis.core import (  # noqa: E402
    QgsApplication,
    QgsCoordinateTransformContext,
    QgsFeature,
    QgsGeometry,
    QgsProject,
    QgsVectorFileWriter,
    QgsVectorLayer,
)

app = QgsApplication([], False)
QgsApplication.initQgis()
import inventory  # noqa: E402

FAILURES = []


def check(label, got, expected):
    ok = got == expected
    print("%s %s : %r" % ("OK  " if ok else "ÉCHEC", label, got))
    if not ok:
        FAILURES.append(label)
        print("     attendu : %r" % (expected,))


def build_gpkg(path, name):
    """Un GeoPackage d'une couche multipolygone `name`, deux objets, un champ texte."""
    os.makedirs(os.path.dirname(path), exist_ok=True)
    mem = QgsVectorLayer(
        "MultiPolygon?crs=EPSG:2154&field=nom:string", name, "memory"
    )
    features = []
    for i, label in enumerate(["A", "B"]):
        f = QgsFeature(mem.fields())
        x = float(700000 + i * 1000)
        f.setGeometry(QgsGeometry.fromWkt(
            "MULTIPOLYGON(((%f 6600000,%f 6600000,%f 6601000,%f 6601000,%f 6600000)))"
            % (x, x + 500, x + 500, x, x)
        ))
        f.setAttributes([label])
        features.append(f)
    assert mem.dataProvider().addFeatures(features)
    options = QgsVectorFileWriter.SaveVectorOptions()
    options.driverName = "GPKG"
    options.layerName = name
    error = QgsVectorFileWriter.writeAsVectorFormatV3(
        mem, path, QgsCoordinateTransformContext(), options
    )
    assert error[0] == QgsVectorFileWriter.NoError, error


def main(work):
    communes = os.path.join(work, "communes.gpkg")
    build_gpkg(communes, "communes")
    build_gpkg(os.path.join(work, "donnees", "limites_cantons.gpkg"), "limites_cantons")
    build_gpkg(os.path.join(work, "projet.cassini", "1-analysis.buffer.gpkg"), "buffer")

    layer = QgsVectorLayer(communes + "|layername=communes", "Communes", "ogr")
    assert layer.isValid(), "GeoPackage illisible"
    project = QgsProject.instance()
    project.addMapLayer(layer)
    qgz = os.path.join(work, "projet.qgz")
    assert project.write(qgz)

    calls = []
    gesture = inventory.ProjectInventoryGesture(None, lambda fn: fn())
    gesture.start({}, lambda result=None, error=None: calls.append((result, error)))
    result, error = calls[0]
    check("geste sans erreur", error, None)
    check("une couche ouverte", len(result["layers"]), 1)
    check("source de la couche ouverte", result["layers"][0].get("source"), "communes.gpkg")
    check("aucun fichier non ouvert dans l'inventaire brut", "unloaded_files" in result, False)

    out = os.path.join(work, "inventaire.json")
    with open(out, "w", encoding="utf-8") as f:
        json.dump(result, f, ensure_ascii=False, indent=2)
    project.clear()
    print("Inventaire brut écrit : %s" % out)
    print("Vue du modèle :")
    print('    cargo run -p cassini-core --example vue_du_modele -- "%s" "%s" '
          '"Ajoute les limites des cantons"' % (out, qgz))


if len(sys.argv) > 1:
    WORK = os.path.abspath(sys.argv[1])
    if os.path.isdir(WORK) and os.listdir(WORK):
        QgsApplication.exitQgis()
        sys.exit("Le dossier %s n'est pas vide : donnez un dossier absent ou vide." % WORK)
    os.makedirs(WORK, exist_ok=True)
else:
    WORK = tempfile.mkdtemp(prefix="cassini-sonde-fichiers-")
try:
    main(WORK)
finally:
    QgsApplication.exitQgis()
print("SONDE %s" % ("ÉCHOUÉE : " + ", ".join(FAILURES) if FAILURES else "RÉUSSIE"))
sys.exit(1 if FAILURES else 0)

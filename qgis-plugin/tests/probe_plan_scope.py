"""Sonde manuelle sous le vrai QGIS : la portée des étapes du plan proposé (ticket 14 du backlog).

Trois temps, aucun modèle :

1. `inventaire <dossier>` (Python de QGIS) : écrit dans `<dossier>` un GeoPackage synthétique de
   deux couches de points — `Communes` (14 objets, un nom par objet) et `Villes du lac`
   (5 objets) —, les ouvre dans un projet, lit l'inventaire par le vrai geste
   `project.inventory`, et écrit `inventaire.json` et `plans.json` (trois cas : tampon sur toute
   la couche, sélection puis tampon sur les 14 communes, sélection puis tampon sur les 5 villes).
2. Le noyau calcule la portée de chaque cas, sans QGIS :
   `cargo run -p cassini-core --example portee_du_plan -- <dossier>/inventaire.json
   <dossier>/plans.json > <dossier>/reponses.json`
3. `panneau <dossier>` (Python de QGIS, avec un affichage, `QT_QPA_PLATFORM=windows`) : montre
   chaque réponse au vrai panneau, imprime les textes des étapes et l'avertissement, et enregistre
   une capture par cas (`plan-<n>.png`), à regarder.

    set QT_QPA_PLATFORM=windows
    "C:\\Program Files\\QGIS 3.44.15\\bin\\python-qgis-ltr.bat" qgis-plugin/tests/probe_plan_scope.py inventaire <dossier>

Aucune donnée hors dépôt n'est utilisée ; rien n'est écrit hors de `<dossier>`.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "qgis-plugin"))

from qgis.core import (  # noqa: E402
    QgsApplication,
    QgsCoordinateTransformContext,
    QgsFeature,
    QgsGeometry,
    QgsPointXY,
    QgsProject,
    QgsVectorFileWriter,
    QgsVectorLayer,
)

REQUEST = "Montre les zones à moins de 5 km d'Annecy"
COMMUNES = [
    "Annecy", "Annemasse", "Bonneville", "Chamonix-Mont-Blanc", "Cluses", "Cran-Gevrier",
    "Évian-les-Bains", "La Roche-sur-Foron", "Passy", "Rumilly", "Saint-Julien-en-Genevois",
    "Sallanches", "Seynod", "Thonon-les-Bains",
]
LAC = ["Annecy", "Doussard", "Duingt", "Sévrier", "Talloires"]


def write_layer(gpkg, name, names, append):
    mem = QgsVectorLayer("Point?crs=EPSG:2154&field=nom:string", name, "memory")
    features = []
    for i, nom in enumerate(names):
        f = QgsFeature(mem.fields())
        f.setGeometry(QgsGeometry.fromPointXY(QgsPointXY(940000 + 3000 * i, 6540000 + 2000 * i)))
        f.setAttributes([nom])
        features.append(f)
    assert mem.dataProvider().addFeatures(features)
    options = QgsVectorFileWriter.SaveVectorOptions()
    options.driverName = "GPKG"
    options.layerName = name
    if append:
        options.actionOnExistingFile = QgsVectorFileWriter.CreateOrOverwriteLayer
    error = QgsVectorFileWriter.writeAsVectorFormatV3(
        mem, gpkg, QgsCoordinateTransformContext(), options
    )
    assert error[0] == QgsVectorFileWriter.NoError, error


def buffer(layer_id):
    return {"command": "analysis.buffer",
            "params": {"layer_id": layer_id, "distance": {"value": 5, "unit": "km"}}}


def select(layer_id):
    return {"command": "analysis.select_by_attribute",
            "params": {"layer_id": layer_id, "field": "nom", "operator": "eq", "value": "Annecy"}}


def inventory_step(folder):
    from cassini_qgis import inventory

    gpkg = os.path.join(folder, "communes.gpkg")
    if os.path.exists(gpkg):
        os.remove(gpkg)
    write_layer(gpkg, "Communes", COMMUNES, False)
    write_layer(gpkg, "Villes du lac", LAC, True)
    project = QgsProject.instance()
    ids = {}
    for name in ("Communes", "Villes du lac"):
        layer = QgsVectorLayer("%s|layername=%s" % (gpkg, name), name, "ogr")
        assert layer.isValid(), name
        project.addMapLayer(layer)
        ids[name] = layer.id()
    assert project.write(os.path.join(folder, "sonde-portee.qgz"))
    calls = []
    gesture = inventory.ProjectInventoryGesture(None, lambda fn: fn())
    gesture.start({}, lambda result=None, error=None: calls.append((result, error)))
    result, error = calls[0]
    assert error is None, error
    with open(os.path.join(folder, "inventaire.json"), "w", encoding="utf-8") as f:
        json.dump(result, f, ensure_ascii=False, indent=1)
    communes, lac = ids["Communes"], ids["Villes du lac"]
    cases = [
        {"request": REQUEST, "plan": {"kind": "calls", "calls": [buffer(communes)]}},
        {"request": REQUEST,
         "plan": {"kind": "calls", "calls": [select(communes), buffer("step:1.layer_id")]}},
        {"request": REQUEST,
         "plan": {"kind": "calls", "calls": [select(lac), buffer("step:1.layer_id")]}},
    ]
    with open(os.path.join(folder, "plans.json"), "w", encoding="utf-8") as f:
        json.dump(cases, f, ensure_ascii=False, indent=1)
    for layer in result["layers"]:
        print("couche %s : %d objets, valeurs de nom : %s" % (
            layer["name"], layer["feature_count"],
            [fl.get("values") for fl in layer["fields"] if fl["name"] == "nom"][0]))
    project.clear()
    print("inventaire.json et plans.json écrits dans", folder)


FAILURES = []


class Actions:
    """Les actions du panneau, sans noyau : la sonde lui donne les réponses elle-même."""

    def propose(self, text, model=None):
        return True

    def __getattr__(self, name):
        return lambda *a, **k: None


CATALOGUE = [
    {"id": "analysis.buffer", "description_fr": "Zone tampon.", "description_en": "Buffer.",
     "cancellable": True, "available": True},
    {"id": "analysis.select_by_attribute", "description_fr": "Sélection par attribut.",
     "description_en": "Select by attribute.", "cancellable": True, "available": True},
]


def panel_step(folder):
    from cassini_qgis import client, panel
    from cassini_qgis.widgets import _StepRow

    with open(os.path.join(folder, "reponses.json"), encoding="utf-8") as f:
        answers = json.load(f)
    # Le projet du premier temps : le panneau nomme les couches comme dans QGIS.
    assert QgsProject.instance().read(os.path.join(folder, "sonde-portee.qgz"))
    for n, answer in enumerate(answers, 1):
        w = panel.CassiniPanel(Actions())
        w.resize(340, 720)
        w.set_ready(CATALOGUE)
        w.show()
        w.input.setPlainText(REQUEST)
        w._send()
        payload = {"plan_id": answer["plan_id"], "plan": answer["plan"]}
        scope = client.scope_of(answer)
        if scope:
            payload["scope"] = scope
        w.on_event(client.PLAN_PROPOSED, payload)
        # Plusieurs tours de mise en page : un libellé qui passe à la ligne prend sa hauteur
        # au second.
        for _ in range(3):
            app.processEvents()
            w.render()
        app.processEvents()
        print("=== Cas %d : %s" % (n, REQUEST))
        for row in w.plan_card.findChildren(_StepRow):
            print("  étape :", row.accessibleName())
        warning = w.scope_warning_note
        print("  avertissement :", warning.text() if warning.isVisible() else "(aucun)")
        texts = [row.accessibleName() for row in w.plan_card.findChildren(_StepRow)]
        # Cas 1 : le plan faux avertit ; cas 2 et 3 : le plan juste n'avertit pas, et le cas 3
        # (une valeur par objet) dit « 1 objet ».
        if (n == 1) != warning.isVisible():
            FAILURES.append("cas %d : avertissement %s" % (n, warning.isVisible()))
        if n == 1 and "14 objets" not in texts[0].replace("\u00a0", " "):
            FAILURES.append("cas 1 : compte absent")
        if n == 3 and "Porte sur 1 objet" not in texts[1]:
            FAILURES.append("cas 3 : « 1 objet » absent")
        path = os.path.join(folder, "plan-%d.png" % n)
        w.grab().save(path)
        print("  capture :", path)
        w.close()


if __name__ == "__main__":
    mode, folder = sys.argv[1], os.path.abspath(sys.argv[2])
    os.makedirs(folder, exist_ok=True)
    app = QgsApplication([], mode == "panneau")
    QgsApplication.initQgis()
    try:
        if mode == "inventaire":
            inventory_step(folder)
        else:
            panel_step(folder)
            print("SONDE %s" % ("ÉCHOUÉE : " + ", ".join(FAILURES) if FAILURES else "RÉUSSIE"))
    finally:
        QgsApplication.exitQgis()
    sys.exit(1 if FAILURES else 0)

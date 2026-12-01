"""Sonde manuelle : captures du vrai panneau Cassini à 340 px, thème sombre (et clair), six états.

À lancer avec le Python de QGIS, avec un affichage (le panneau est construit et rendu) :

    set QT_QPA_PLATFORM=windows
    set CASSINI_CORE=<cassini.exe>
    "C:\\Program Files\\QGIS 3.44.15\\bin\\python-qgis-ltr.bat" qgis-plugin/tests/probe_panel_sombre.py [<dossier de sortie>]

Remplace l'outil de capture jeté de l'epic 12 (`%TEMP%/capture-panneau/capture.py`). Le vrai panneau
est piloté par les événements que le noyau lui envoie (`plan_proposed`, `plan_step`, `plan_done`,
`plan_exec_failed`) : repos, composition, plan proposé, exécution, résultat, erreur d'étape. Le
catalogue vient du vrai noyau (`session.hello`). Rien n'est exécuté ni écrit au projet. La palette
sombre est celle de Fusion foncé : les couleurs d'un vrai QGIS « Night Mapping » sont à relever à part.
Les PNG sont à ouvrir et à regarder : la sonde ne juge pas le rendu.
"""

import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "qgis-plugin"))

from qgis.core import QgsApplication  # noqa: E402
from qgis.PyQt.QtCore import Qt  # noqa: E402
from qgis.PyQt.QtGui import QColor, QPalette  # noqa: E402

app = QgsApplication([], True)
QgsApplication.initQgis()
from cassini_qgis import client, panel  # noqa: E402

OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.environ.get("TEMP", "."), "capture-panneau")
os.makedirs(OUT, exist_ok=True)
CORE = os.environ.get("CASSINI_CORE") or os.path.join(ROOT, "target", "release", "cassini.exe")
if not os.path.isfile(CORE):
    sys.exit("noyau introuvable : poser CASSINI_CORE")


def catalogue():
    """Le catalogue annoncé par le vrai noyau à `session.hello`."""
    hello = {"jsonrpc": "2.0", "id": 1, "method": "session.hello",
             "params": {"protocol_version": 2, "commands": [], "project": os.path.join(OUT, "p.qgz")}}
    p = subprocess.run([CORE, "serve"], input=json.dumps(hello) + "\n", capture_output=True, text=True,
                       encoding="utf-8", timeout=60)
    for line in p.stdout.splitlines():
        try:
            r = json.loads(line)
        except ValueError:
            continue
        if r.get("id") == 1 and "result" in r:
            return r["result"].get("catalogue") or r["result"].get("commands") or []
    sys.exit("session.hello sans catalogue : %s" % p.stdout[:300])


def dark_palette():
    p = QPalette()
    p.setColor(QPalette.ColorRole.Window, QColor(45, 45, 48))
    p.setColor(QPalette.ColorRole.WindowText, QColor(230, 230, 230))
    p.setColor(QPalette.ColorRole.Base, QColor(30, 30, 30))
    p.setColor(QPalette.ColorRole.AlternateBase, QColor(45, 45, 48))
    p.setColor(QPalette.ColorRole.Text, QColor(230, 230, 230))
    p.setColor(QPalette.ColorRole.Button, QColor(60, 60, 64))
    p.setColor(QPalette.ColorRole.ButtonText, QColor(230, 230, 230))
    p.setColor(QPalette.ColorRole.Highlight, QColor(42, 130, 218))
    p.setColor(QPalette.ColorRole.HighlightedText, QColor(255, 255, 255))
    # Groupe « désactivé » : sans lui, Qt garde ses gris clairs et les zones inactives restent claires.
    off = QPalette.ColorGroup.Disabled
    p.setColor(off, QPalette.ColorRole.Button, QColor(52, 52, 55))
    p.setColor(off, QPalette.ColorRole.ButtonText, QColor(130, 130, 130))
    p.setColor(off, QPalette.ColorRole.WindowText, QColor(130, 130, 130))
    p.setColor(off, QPalette.ColorRole.Text, QColor(130, 130, 130))
    p.setColor(off, QPalette.ColorRole.Base, QColor(40, 40, 42))
    return p


class Actions:
    """Les actions du panneau, sans noyau : la sonde pilote les événements elle-même."""

    def propose(self, text, model=None):
        return True

    def __getattr__(self, name):
        return lambda *a, **k: None


PLAN = {"kind": "calls", "calls": [
    {"command": "analysis.buffer", "params": {"layer_id": "gares", "distance": {"value": 500, "unit": "m"}}},
    {"command": "analysis.intersect", "params": {"layer_id": "parcelles", "overlay_layer_id": "step:1.layer_id"}},
    {"command": "layout.export_pdf", "params": {"title": "Parcelles à moins de 500 m d'une gare"}},
]}
CAT = catalogue()


def build(dark):
    app.setStyle("Fusion")  # le style Windows natif ignore la palette ; QGIS pose son propre style
    app.setPalette(dark_palette() if dark else app.style().standardPalette())
    w = panel.CassiniPanel(Actions())
    w.resize(340, 720)
    w.set_ready(CAT)
    w.show()
    return w


def shot(w, name, dark):
    app.processEvents()
    w.render()
    app.processEvents()
    path = os.path.join(OUT, "340-%s-%s.png" % ("sombre" if dark else "clair", name))
    w.grab().save(path)
    print(path, flush=True)


for dark in (True, False):
    w = build(dark)
    shot(w, "1-repos", dark)
    w.input.setPlainText("Trouve les parcelles à moins de 500 m d'une gare et sors la carte en PDF.")
    w._send()
    shot(w, "2-composition", dark)
    w.on_event(client.PLAN_PROPOSED, {"plan_id": 1, "plan": PLAN})
    shot(w, "3-plan-propose", dark)
    w.on_event(client.PLAN_STEP, {"step": 1, "command": "analysis.buffer"})
    shot(w, "4-execution", dark)
    w.on_event(client.PLAN_STEP, {"step": 2, "command": "analysis.intersect"})
    w.on_event(client.PLAN_EXEC_FAILED, {"code": "analysis.crs_not_metric", "step": 2,
                                          "message": "La couche est en degrés : donnez un système en mètres.",
                                          "outputs": []})
    shot(w, "6-erreur-d-etape", dark)
    w.close()
    w = build(dark)
    w.input.setPlainText("Trouve les parcelles à moins de 500 m d'une gare et sors la carte en PDF.")
    w._send()
    w.on_event(client.PLAN_PROPOSED, {"plan_id": 2, "plan": PLAN})
    for n, c in enumerate(("analysis.buffer", "analysis.intersect", "layout.export_pdf"), 1):
        w.on_event(client.PLAN_STEP, {"step": n, "command": c})
    w.on_event(client.PLAN_DONE, {"steps": [
        {"step": 1, "command": "analysis.buffer", "result": {"layer_id": "1_buffer", "feature_count": 2}},
        {"step": 2, "command": "analysis.intersect", "result": {"layer_id": "2_inter", "feature_count": 37}},
        {"step": 3, "command": "layout.export_pdf", "result": {"file": "p.cassini/3-layout.export_pdf.pdf",
                                                                  "page_count": 1, "layer_count": 4}},
    ]})
    shot(w, "5-resultat", dark)
    w.close()
print("TERMINE : captures dans", OUT)

"""Copies de projet des sondes : une seule, la dernière, reste après chaque lancement.

Les sondes (`probe_demo.py`, `probe_demo_chaine.py`, `probe_recette.py`) ne touchent jamais au projet
donné : elles travaillent sur une copie `<projet>-<étiquette>-<date>.qgz` posée à côté, avec son
dossier de sorties `.cassini/`. Sans ménage, chaque lancement en laissait une de plus (63 copies, 17 Go
à Annecy). `fresh_copy` supprime les copies des lancements précédents, puis fait la nouvelle : la
dernière reste là, pour ouvrir son PDF et regarder le rendu après le verdict.
"""

import os
import re
import shutil
import time


def stale_copies(original, tag):
    """Chemins (projet et dossier de sorties) des copies `tag` de `original`, anciennes comprises."""
    folder, name = os.path.split(os.path.abspath(original))
    stem, ext = os.path.splitext(name)
    pattern = re.compile(r"^%s-%s-\d{8}-\d{6}(\.cassini)?$" % (re.escape(stem), re.escape(tag)))
    found = []
    for entry in os.listdir(folder):
        base = entry[: -len(ext)] if entry.endswith(ext) else entry
        if pattern.match(base) or pattern.match(entry):
            found.append(os.path.join(folder, entry))
    return found


def fresh_copy(original, tag):
    """Supprime les copies `tag` précédentes de `original`, copie le projet, rend le chemin neuf."""
    original = os.path.abspath(original)
    stem, ext = os.path.splitext(original)
    for path in stale_copies(original, tag):
        if os.path.isdir(path):
            shutil.rmtree(path, ignore_errors=True)
        else:
            try:
                os.remove(path)
            except OSError:
                pass
    copy = "%s-%s-%s%s" % (stem, tag, time.strftime("%Y%m%d-%H%M%S"), ext)
    shutil.copyfile(original, copy)
    return copy

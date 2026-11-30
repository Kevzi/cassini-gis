"""Widgets et petits helpers du panneau Cassini : listes liées aux couches et aux champs,
saisie, ligne d'étape, groupe repliable. Qt uniquement par `qgis.PyQt` (AD-18).

Sortis de `panel.py` (ticket 63) sans changement de comportement ; `panel.py` en
réexporte les noms. Aucune logique métier (AD-4).
"""

import contextlib

from qgis.PyQt.QtCore import Qt
from qgis.PyQt.QtGui import QFontDatabase
from qgis.PyQt.QtWidgets import (
    QComboBox,
    QFrame,
    QHBoxLayout,
    QLabel,
    QListWidget,
    QListWidgetItem,
    QPlainTextEdit,
    QSizePolicy,
    QToolButton,
    QVBoxLayout,
    QWidget,
)

from . import layer_remove


class LayerCombo(QComboBox):
    """Liste déroulante des couches du projet, relue à chaque ouverture."""

    def __init__(self, parent=None):
        super().__init__(parent)
        self.reload()

    def reload(self):
        from qgis.core import QgsProject

        keep = self.currentData()
        self.clear()
        for node in QgsProject.instance().layerTreeRoot().findLayers():
            layer = node.layer()
            if layer is not None:
                self.addItem(layer.name(), layer.id())
        index = self.findData(keep)
        if index >= 0:
            self.setCurrentIndex(index)

    def showPopup(self):
        self.reload()
        super().showPopup()


class FieldCombo(QComboBox):
    """Liste déroulante des champs de la couche choisie dans une `LayerCombo`, relue quand
    cette couche change et à chaque ouverture. Reliée après coup (`bind`) : les champs du
    formulaire sont rangés par ordre alphabétique, `field` vient avant `layer_id`."""

    def __init__(self, parent=None, optional=False, empty_text=""):
        super().__init__(parent)
        self._layer_combo = None
        self._optional = optional
        self._empty_text = empty_text

    def bind(self, layer_combo):
        self._layer_combo = layer_combo
        layer_combo.currentIndexChanged.connect(lambda _=0: self.reload())
        self.reload()

    def reload(self):
        from qgis.core import QgsProject

        keep = self.currentData()
        self.clear()
        layer_id = self._layer_combo.currentData() if self._layer_combo is not None else None
        layer = QgsProject.instance().mapLayer(layer_id or "")
        if self._optional:
            self.addItem(self._empty_text, "")
        if layer is not None and hasattr(layer, "fields"):
            for f in layer.fields():
                self.addItem(f.name(), f.name())
        index = self.findData(keep)
        if index >= 0:
            self.setCurrentIndex(index)

    def showPopup(self):
        self.reload()
        super().showPopup()


class FieldList(QListWidget):
    """Liste à cases à cocher des champs de la couche choisie dans une `LayerCombo`, relue quand
    cette couche change. Les noms cochés restent cochés si la nouvelle couche les porte aussi."""

    def __init__(self, parent=None):
        super().__init__(parent)
        self._layer_combo = None
        self.setMaximumHeight(120)

    def bind(self, layer_combo):
        self._layer_combo = layer_combo
        layer_combo.currentIndexChanged.connect(lambda _=0: self.reload())
        self.reload()

    def reload(self):
        from qgis.core import QgsProject

        keep = set(self.checked())
        self.clear()
        layer_id = self._layer_combo.currentData() if self._layer_combo is not None else None
        layer = QgsProject.instance().mapLayer(layer_id or "")
        if layer is not None and hasattr(layer, "fields"):
            for f in layer.fields():
                item = QListWidgetItem(f.name())
                item.setFlags(item.flags() | Qt.ItemFlag.ItemIsUserCheckable)
                item.setCheckState(Qt.CheckState.Checked if f.name() in keep else Qt.CheckState.Unchecked)
                self.addItem(item)

    def checked(self):
        """Noms cochés, dans l'ordre de la couche."""
        names = []
        for i in range(self.count()):
            item = self.item(i)
            if item.checkState() == Qt.CheckState.Checked:
                names.append(item.text())
        return names


class RequestEdit(QPlainTextEdit):
    """Saisie principale : Entrée envoie, Maj+Entrée saute une ligne, Tab change de champ."""

    def __init__(self, on_submit, parent=None):
        super().__init__(parent)
        self._on_submit = on_submit
        self.setTabChangesFocus(True)

    def keyPressEvent(self, event):
        if event.key() in (Qt.Key.Key_Return, Qt.Key.Key_Enter) and not (
            event.modifiers() & Qt.KeyboardModifier.ShiftModifier
        ):
            self._on_submit()
            return
        super().keyPressEvent(event)


def _announce(widget, text):
    """Annonce aux lecteurs d'écran (zone vivante), sans jamais lever d'exception."""
    with contextlib.suppress(Exception):
        from qgis.PyQt.QtGui import QAccessible, QAccessibleEvent

        widget.setAccessibleDescription(text)
        QAccessible.updateAccessibility(
            QAccessibleEvent(widget, QAccessible.Event.NameChanged)
        )


def _live_layer_name(layer_id):
    """Nom de la couche dans le projet QGIS, ou None ; jamais d'exception."""
    try:
        from qgis.core import QgsProject

        layer = QgsProject.instance().mapLayer(layer_id)
        return layer.name() if layer is not None else None
    except Exception:
        return None


def _layer_name(layer_id):
    """Nom de la couche dans le projet QGIS, ou None ; jamais d'exception. Une couche retirée
    du projet par `layer.remove` garde le nom qu'elle avait, pour l'affichage seulement."""
    return layer_remove.display_name(layer_id, _live_layer_name)


def _title(text_label):
    font = text_label.font()
    font.setBold(True)
    text_label.setFont(font)
    return text_label


def _mono(widget):
    widget.setFont(QFontDatabase.systemFont(QFontDatabase.SystemFont.FixedFont))
    return widget


def _wrap(label, plain=False, selectable=True):
    """Libellé qui passe à la ligne ; `plain` : texte venu d'ailleurs, jamais interprété."""
    label.setWordWrap(True)
    if plain:
        label.setTextFormat(Qt.TextFormat.PlainText)
    if selectable:
        label.setTextInteractionFlags(Qt.TextInteractionFlag.TextSelectableByMouse)
    return label


def _hline():
    """Filet du thème."""
    line = QFrame()
    line.setFrameShape(QFrame.Shape.HLine)
    line.setFrameShadow(QFrame.Shadow.Sunken)
    return line


def _card(name="cassiniCard"):
    """Carte du fil : un simple cadre stylé (DESIGN.md, `card`), qui grandit avec son contenu."""
    frame = QFrame()
    frame.setObjectName(name)
    layout = QVBoxLayout(frame)
    layout.setContentsMargins(8, 8, 8, 8)
    layout.setSpacing(6)
    return frame, layout


def _clear(layout):
    while layout.count():
        item = layout.takeAt(0)
        widget = item.widget()
        if widget is not None:
            widget.setParent(None)
            widget.deleteLater()


class _StepRow(QFrame):
    """Une étape : icône, mot d'état en demi-gras, libellé, et son message en erreur.

    L'étape en cours porte le marqueur (propriété `current`, stylée par la feuille de la
    carte). Un clic montre son détail.

    `parent` : la carte qui la reçoit. Créés sans parent, la ligne et ses libellés
    résolvaient leur police pour l'écran principal (96 ppp) et la gardaient une fois posés
    dans la carte (Qt ne compare pas la résolution des polices) ; peints à 144 ppp sur un
    écran mis à l'échelle (150 %), ils débordaient de leur taille mesurée : mot d'état
    tronqué, texte rogné en hauteur (défaut de 12.1 relevé en 12.2).
    """

    def __init__(self, icon, word, text, message="", current=False, on_click=None, parent=None):
        super().__init__(parent)
        self.setObjectName("cassiniStep")
        self.setProperty("current", bool(current))
        self._on_click = on_click
        row = QHBoxLayout(self)
        row.setContentsMargins(4, 3, 4, 3)
        row.setSpacing(6)
        top = Qt.AlignmentFlag.AlignTop
        # Libellés créés dans la ligne : leur police est résolue pour l'écran de la carte.
        row.addWidget(QLabel(icon, self), 0, top)
        row.addWidget(_title(QLabel(word, self)), 0, top)
        col = QVBoxLayout()
        col.setContentsMargins(0, 0, 0, 0)
        col.setSpacing(2)
        col.addWidget(_wrap(QLabel(text, self), plain=True, selectable=False))
        if message:
            col.addWidget(_wrap(QLabel(message, self), plain=True, selectable=False))
        row.addLayout(col, 1)
        self.setAccessibleName(" ".join(p for p in (word, text, message) if p))
        if on_click is not None:  # au clavier aussi : Tab, puis Entrée ou Espace
            self.setFocusPolicy(Qt.FocusPolicy.StrongFocus)

    def mousePressEvent(self, event):
        if self._on_click is not None:
            self._on_click()
        super().mousePressEvent(event)

    def keyPressEvent(self, event):
        keys = (Qt.Key.Key_Return, Qt.Key.Key_Enter, Qt.Key.Key_Space)
        if self._on_click is not None and event.key() in keys:
            self._on_click()
            return
        super().keyPressEvent(event)


class _Fold(QWidget):
    """Groupe repliable natif : une flèche à bascule et un contenu.

    `wide` : ligne de repli pleine largeur (Journal, Mode expert).
    """

    def __init__(self, on_toggle=None, wide=False):
        super().__init__()
        self._on_toggle = on_toggle
        self.button = QToolButton()
        self.button.setCheckable(True)
        self.button.setToolButtonStyle(Qt.ToolButtonStyle.ToolButtonTextBesideIcon)
        if wide:
            self.button.setSizePolicy(QSizePolicy.Policy.Expanding, QSizePolicy.Policy.Fixed)
            # Jamais plus haut que son contenu : la place libre revient au fil.
            self.setSizePolicy(QSizePolicy.Policy.Preferred, QSizePolicy.Policy.Maximum)
        else:
            self.button.setAutoRaise(True)  # repli plat dans une carte (« Détails techniques »)
        self.button.toggled.connect(self._toggled)
        self.body = QWidget()
        self.body.setVisible(False)
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.addWidget(self.button)
        layout.addWidget(self.body)
        self._sync(False)

    def _sync(self, opened):
        self.button.setArrowType(
            Qt.ArrowType.DownArrow if opened else Qt.ArrowType.RightArrow
        )

    def _toggled(self, opened):
        self._sync(opened)
        self.body.setVisible(opened)
        if self._on_toggle is not None:
            self._on_toggle(opened)

    def set_open(self, opened):
        self.button.setChecked(opened)

    def is_open(self):
        return self.button.isChecked()

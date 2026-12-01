import hashlib
import http.client
import json
import re
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import archive_extension as ae  # noqa: E402
import telecharger_modele as tm  # noqa: E402
import verifier_taille as vt  # noqa: E402


class Base(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.d = Path(self._t.name)
        self.addCleanup(self._t.cleanup)


class TestArchive(Base):
    def source(self):
        s = self.d / "cassini_qgis"
        (s / "__pycache__").mkdir(parents=True)
        (s / "__pycache__" / "x.pyc").write_bytes(b"\x00\x01")
        (s / "a.py").write_text("x = 1\n", encoding="utf-8")
        (s / "metadata.txt").write_text("[general]\n", encoding="utf-8")
        return s

    def test_archive_propre(self):
        out = self.d / "o" / "e.zip"
        ae.construire(self.source(), out)
        with zipfile.ZipFile(out) as z:
            self.assertEqual(sorted(z.namelist()), ["cassini_qgis/a.py", "cassini_qgis/metadata.txt"])

    def test_refuse_binaire_par_extension(self):
        s = self.source()
        (s / "noyau.exe").write_bytes(b"texte")
        with self.assertRaises(ae.ArchiveErreur):
            ae.construire(s, self.d / "e.zip")
        self.assertFalse((self.d / "e.zip").exists())

    def test_refuse_binaire_par_signature(self):
        s = self.source()
        (s / "mystere.dat").write_bytes(b"MZ\x90\x00")
        with self.assertRaises(ae.ArchiveErreur):
            ae.construire(s, self.d / "e.zip")

    def test_refuse_trop_lourd(self):
        s = self.source()
        (s / "gros.txt").write_bytes(b"a" * 10000)
        with self.assertRaises(ae.ArchiveErreur):
            ae.construire(s, self.d / "e.zip", limite=100)
        self.assertFalse((self.d / "e.zip").exists())

    def test_vraie_extension_passe(self):
        out = self.d / "vraie.zip"
        self.assertLess(ae.construire(ae.SOURCE, out), ae.LIMITE)

    def test_vraie_archive_pour_le_depot_d_extensions(self):
        out = self.d / "vraie.zip"
        ae.construire(ae.SOURCE, out)
        with zipfile.ZipFile(out) as z:
            noms = set(z.namelist())
            self.assertIn("cassini_qgis/LICENSE", noms)
            self.assertIn("cassini_qgis/assets/logo-cassini-light.svg", noms)
            self.assertIn("cassini_qgis/metadata.txt", noms)

    def test_publication_vraie_extension(self):
        ae.verifier_publication(ae.SOURCE)

    def test_publication_refuse_licence_absente_ou_cle_vide(self):
        s = self.source()
        with self.assertRaises(ae.ArchiveErreur):
            ae.verifier_publication(s)
        (s / "i.svg").write_text("<svg/>", encoding="utf-8")
        cles = "".join(f"{k}=x\n" for k in ae.CLES_PUBLICATION if k != "icon")
        (s / "metadata.txt").write_text("[general]\n" + cles + "icon=i.svg\n", encoding="utf-8")
        with self.assertRaisesRegex(ae.ArchiveErreur, "LICENSE"):
            ae.verifier_publication(s)
        (s / "LICENSE").write_text("GPL", encoding="utf-8")
        ae.verifier_publication(s)
        (s / "metadata.txt").write_text("[general]\nemail=\n", encoding="utf-8")
        with self.assertRaisesRegex(ae.ArchiveErreur, "email"):
            ae.verifier_publication(s)

    def test_extension_vide(self):
        s = self.d / "vide"
        s.mkdir()
        with self.assertRaises(ae.ArchiveErreur):
            ae.construire(s, self.d / "e.zip")
        self.assertFalse((self.d / "e.zip").exists())

    def test_main_code_1(self):
        self.assertEqual(ae.main(["--source", str(self.d / "absent"), "--sortie", str(self.d / "e.zip")]), 1)


class TestModele(Base):
    def setUp(self):
        super().setUp()
        self.attentes = []
        self._dormir = lambda s: self.attentes.append(s)

    def decl(self, contenu: bytes, sha=None, taille=None):
        src = self.d / "src.gguf"
        src.write_bytes(contenu)
        return {
            "url": src.as_uri(),
            "sha256": sha or hashlib.sha256(contenu).hexdigest(),
            "taille": len(contenu) if taille is None else taille,
            "nom_installe": "m.gguf",
        }

    def test_modele_valide(self):
        out = self.d / "m" / "m.gguf"
        tm.telecharger(self.decl(b"gguf"), out, marge=0)
        self.assertEqual(out.read_bytes(), b"gguf")

    def test_empreinte_fausse(self):
        out = self.d / "m.gguf"
        with self.assertRaises(tm.ModeleErreur):
            tm.telecharger(self.decl(b"gguf", sha="0" * 64), out, marge=0)
        self.assertFalse(out.exists())

    def test_taille_fausse(self):
        with self.assertRaises(tm.ModeleErreur):
            tm.telecharger(self.decl(b"gguf", taille=99), self.d / "m.gguf", marge=0)
        self.assertFalse((self.d / "m.gguf").exists())

    def test_coupure_en_cours_de_telechargement(self):
        class Coupe:
            def __enter__(s):
                return s

            def __exit__(s, *a):
                return False

            def read(s, n):
                raise http.client.IncompleteRead(b"par")

        out = self.d / "m.gguf"
        orig = tm.urllib.request.urlopen
        tm.urllib.request.urlopen = lambda *a, **k: Coupe()
        try:
            with self.assertRaises(tm.ModeleErreur):
                tm.telecharger(self.decl(b"gguf"), out, marge=0, dormir=self._dormir)
        finally:
            tm.urllib.request.urlopen = orig
        self.assertFalse(out.exists())

    def test_coupure_passagere_puis_reprise(self):
        contenu = b"gguf" * 10
        d = self.decl(contenu)
        reel = tm.urllib.request.urlopen
        appels = []

        class Coupe:
            def __enter__(s):
                return s

            def __exit__(s, *a):
                return False

            def read(s, n):
                raise http.client.IncompleteRead(b"par")

        def faux(url, timeout=None):
            appels.append(url)
            return Coupe() if len(appels) <= 2 else reel(url, timeout=timeout)

        out = self.d / "m.gguf"
        tm.urllib.request.urlopen = faux
        try:
            tm.telecharger(d, out, marge=0, dormir=self._dormir)
        finally:
            tm.urllib.request.urlopen = reel
        self.assertEqual(len(appels), 3)
        self.assertEqual(out.read_bytes(), contenu)
        self.assertEqual(len(self.attentes), 2)
        self.assertLess(self.attentes[0], self.attentes[1])

    def test_trois_essais_au_plus(self):
        d = self.decl(b"gguf")
        d["url"] = (self.d / "absent.gguf").as_uri()
        with self.assertRaises(tm.ModeleErreur) as c:
            tm.telecharger(d, self.d / "m.gguf", marge=0, dormir=self._dormir)
        self.assertIn("3 essais", str(c.exception))
        self.assertEqual(len(self.attentes), 2)

    def test_adresse_http_refusee_avant_connexion(self):
        d = self.decl(b"gguf")
        d["url"] = "http://exemple.invalid/m.gguf"
        reel = tm.urllib.request.urlopen

        def interdit(*a, **k):
            raise AssertionError("connexion tentée")

        tm.urllib.request.urlopen = interdit
        try:
            with self.assertRaises(tm.ModeleErreur) as c:
                tm.telecharger(d, self.d / "m.gguf", marge=0)
        finally:
            tm.urllib.request.urlopen = reel
        self.assertIn("https", str(c.exception))

    def test_redirection_vers_http_refusee(self):
        h = tm._RedirectionHttps()
        req = tm.urllib.request.Request("https://huggingface.co/m.gguf")
        with self.assertRaises(tm.ModeleErreur) as c:
            h.redirect_request(req, None, 302, "Found", {}, "http://exemple.invalid/m.gguf")
        self.assertIn("https", str(c.exception))
        suite = h.redirect_request(req, None, 302, "Found", {}, "https://cdn.exemple.invalid/m.gguf")
        self.assertEqual(suite.full_url, "https://cdn.exemple.invalid/m.gguf")

    def test_delai_global_depasse(self):
        out = self.d / "m.gguf"
        with self.assertRaises(tm.ModeleErreur) as c:
            tm.telecharger(self.decl(b"gguf"), out, marge=0, delai_global=-1.0, dormir=self._dormir)
        self.assertIn("délai global", str(c.exception))
        self.assertFalse(out.exists())
        self.assertEqual(self.attentes, [])

    def test_delai_global_en_cours_de_lecture(self):
        out = self.d / "m.gguf"
        horloge = iter([0.0, 0.0, 10.0, 10.0, 10.0])
        reel = tm.time.monotonic
        tm.time.monotonic = lambda: next(horloge)
        try:
            with self.assertRaises(tm.ModeleErreur) as c:
                tm.telecharger(self.decl(b"gguf"), out, marge=0, delai_global=5.0, dormir=self._dormir)
        finally:
            tm.time.monotonic = reel
        self.assertIn("délai global", str(c.exception))
        self.assertFalse(out.exists())

    def test_declaration_sha_et_taille_invalides(self):
        for champ, valeur in (("sha256", "A" * 64), ("sha256", "z" * 64), ("sha256", "0" * 63),
                              ("taille", 0), ("taille", -1), ("taille", "12"), ("taille", True)):
            d = {"url": "x", "sha256": "0" * 64, "taille": 1, "nom_installe": "m", champ: valeur}
            f = self.d / "d.json"
            f.write_text(json.dumps(d), encoding="utf-8")
            with self.assertRaises(tm.ModeleErreur, msg=f"{champ}={valeur!r}"):
                tm.lire_declaration(f)

    def test_introuvable(self):
        d = self.decl(b"gguf")
        d["url"] = (self.d / "absent.gguf").as_uri()
        with self.assertRaises(tm.ModeleErreur):
            tm.telecharger(d, self.d / "m.gguf", marge=0, dormir=self._dormir)

    def test_espace_insuffisant(self):
        with self.assertRaises(tm.ModeleErreur):
            tm.verifier_espace(self.d, 1, marge=1 << 60)

    def test_declaration_du_depot(self):
        d = tm.lire_declaration()
        self.assertEqual(d["sha256"], "f036c42b9143eb21c3176c71b6ba3069779f5be9b4b4839ea9c2db109a4e5698")
        self.assertEqual(d["taille"], 2783446944)
        self.assertTrue(d["url"].endswith("/cassini-composition-4b-0.4.0-Q4_K_M.gguf"))
        self.assertTrue(d["url"].startswith("https://huggingface.co/KevziFar/cassini-composition-4b-GGUF/"))

    def test_aucun_nom_ni_empreinte_de_modele_en_dur_ne_differe_de_la_declaration(self):
        """`installer/modele.json` est la source ; tout nom `cassini-composition-4b-X.Y.Z-…gguf` ou
        empreinte de 64 chiffres écrits ailleurs doit être celui de la déclaration (rétro de
        l'epic publication, A3 : le modèle avait changé sans que les installeurs suivent)."""
        import re
        d = tm.lire_declaration()
        racine = Path(__file__).resolve().parents[2]
        fichiers = [
            ".github/workflows/release.yml",
            "installer/cassini-hors-ligne.iss",
            "installer/assembler_linux.py",
            "installer/telecharger_modele.py",
            "docs/modele-hugging-face/publier.ps1",
            "docs/modele-hugging-face/README.md",
            "docs/publier-une-version.md",
        ]
        noms_ok = {d["nom_installe"]}
        EMPREINTE_DU_MODELE = (
            "installer/cassini-hors-ligne.iss",
            "docs/modele-hugging-face/publier.ps1",
            "docs/modele-hugging-face/README.md",
        )
        for rel in fichiers:
            texte = (racine / rel).read_text(encoding="utf-8")
            for nom in re.findall(r"cassini-composition-4b-\d+\.\d+\.\d+-Q4_K_M\\?\.gguf", texte):
                nom = nom.replace("\\", "")
                self.assertIn(nom, noms_ok, "%s cite %s, la déclaration dit %s" % (rel, nom, d["nom_installe"]))
            if rel not in EMPREINTE_DU_MODELE:
                continue  # d'autres empreintes (SDK, outils) vivent dans ces fichiers
            for h in re.findall(r"\b[0-9a-f]{64}\b", texte):
                self.assertEqual(h, d["sha256"], "%s porte une empreinte qui diffère de la déclaration" % rel)

    def test_declaration_incomplete(self):
        f = self.d / "d.json"
        f.write_text(json.dumps({"url": "x"}), encoding="utf-8")
        with self.assertRaises(tm.ModeleErreur):
            tm.lire_declaration(f)


class TestTaille(Base):
    def test_sous_le_seuil(self):
        f = self.d / "i.exe"
        f.write_bytes(b"abc")
        self.assertEqual(vt.verifier(f), 3)

    def test_au_dessus_du_seuil(self):
        f = self.d / "i.exe"
        f.write_bytes(b"abc")
        with self.assertRaises(ValueError):
            vt.verifier(f, seuil=2)


class TestScriptSansReseau(unittest.TestCase):
    def test_iss_sans_code_reseau(self):
        chemin = Path(__file__).resolve().parent.parent / "cassini-hors-ligne.iss"
        texte = chemin.read_text(encoding="utf-8").lower().replace("kevzi.github.io", "")
        for mot in ("downloadtemporaryfile", "tdownloadwizardpage", "http://", "https://", "urlmon", "wininet", "winhttp", "internetopen"):
            self.assertNotIn(mot, texte, mot)

    def test_declaration_existante_d_un_autre_modele_jamais_ecrasee(self):
        iss = (Path(__file__).resolve().parent.parent / "cassini-hors-ligne.iss").read_text(encoding="utf-8")
        self.assertIn("NomDecl := '{#Declaration}';", iss)
        self.assertIn("(Pos('{#NomModele}', String(Existant)) = 0)", iss)
        self.assertIn("NomDecl := Copy('{#NomModele}', 1, Length('{#NomModele}') - 5) + '.modele.json';", iss)
        self.assertNotIn("ExpandConstant('{app}" + chr(92) + "bin" + chr(92) + "models" + chr(92) + "{#Declaration}')", iss)

    def test_nom_modele_egal_a_la_declaration(self):
        iss = (Path(__file__).resolve().parent.parent / "cassini-hors-ligne.iss").read_text(encoding="utf-8")
        nom = re.search(r'^#define NomModele "([^"]+)"', iss, re.M).group(1)
        self.assertEqual(nom, tm.lire_declaration()["nom_installe"])


class TestEmpreinteDeclaration(unittest.TestCase):
    def test_iss_declare_l_empreinte_du_manifeste(self):
        racine = Path(__file__).resolve().parent.parent
        texte = (racine / "cassini-hors-ligne.iss").read_text(encoding="utf-8")
        sha = json.loads((racine / "modele.json").read_text(encoding="utf-8"))["sha256"]
        self.assertIn(f'#define EmpreinteModele "{sha}"', texte)
        self.assertIn('"model_sha256": "{#EmpreinteModele}"', texte)


if __name__ == "__main__":
    unittest.main()

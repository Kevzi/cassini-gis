"""Tests sans QGIS du ménage des copies de sondes."""

import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import probe_copies  # noqa: E402


def touch(path, directory=False):
    if directory:
        os.makedirs(path)
        open(os.path.join(path, "sortie.txt"), "w").close()
    else:
        open(path, "w").close()


class FreshCopyTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="cassini-copies-")
        self.original = os.path.join(self.dir, "projet-test.qgz")
        touch(self.original)

    def names(self):
        return sorted(os.listdir(self.dir))

    def test_old_copies_and_their_outputs_go_and_only_the_new_one_stays(self):
        touch(os.path.join(self.dir, "projet-test-demo-20261101-100000.qgz"))
        touch(os.path.join(self.dir, "projet-test-demo-20261101-100000.cassini"), directory=True)
        touch(os.path.join(self.dir, "projet-test-demo-20261102-100000.qgz"))
        copy = probe_copies.fresh_copy(self.original, "demo")
        left = [n for n in self.names() if "-demo-" in n]
        self.assertEqual(left, [os.path.basename(copy)])

    def test_the_original_other_tags_and_other_projects_are_never_touched(self):
        keep = [
            "projet-test.cassini",  # le dossier du vrai projet
            "projet-test-recette-20261101-100000.qgz",  # une autre étiquette
            "projet-test-extra-demo-20261101-100000.qgz",  # un autre projet qui commence pareil
            "projet-test-demo-notes.txt",  # pas une copie : pas de date
            "projet-test-demo-20261101-100000.bak",  # autre extension
        ]
        for name in keep:
            touch(os.path.join(self.dir, name), directory=name.endswith(".cassini"))
        probe_copies.fresh_copy(self.original, "demo")
        for name in keep + ["projet-test.qgz"]:
            self.assertIn(name, self.names())

    def test_the_new_copy_is_the_content_of_the_original(self):
        with open(self.original, "w") as f:
            f.write("projet")
        copy = probe_copies.fresh_copy(self.original, "recette")
        with open(copy) as f:
            self.assertEqual(f.read(), "projet")


if __name__ == "__main__":
    unittest.main()

import unittest
from compiler.reference import Invalid, run
from compiler.revision import revision, replace

class RevisionTests(unittest.TestCase):
    def test_atomic_replace(self):
        source = ["add", ["i", 1], ["i", 2]]
        base = revision(source)
        result, head = replace(source, base, [2], ["i", 9])
        self.assertEqual(run(result), 10)
        self.assertEqual(run(source), 3)
        self.assertEqual(head, revision(result))
        self.assertNotEqual(base, head)
    def test_conflict(self):
        with self.assertRaisesRegex(Invalid, "E_CONFLICT"):
            replace(["i", 1], revision(["i", 2]), [], ["i", 3])
    def test_invalid_edit(self):
        source = ["add", ["i", 1], ["i", 2]]
        with self.assertRaisesRegex(Invalid, "E_TYPE"):
            replace(source, revision(source), [1], ["b", True])
    def test_invalid_path(self):
        with self.assertRaisesRegex(Invalid, "E_PATH"):
            replace(["i", 1], revision(["i", 1]), [1], ["i", 2])

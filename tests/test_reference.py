import unittest
from compiler.reference import run, Invalid, MAX, MIN

class ReferenceTests(unittest.TestCase):
    def test_arithmetic(self):
        self.assertEqual(run(["add", ["i", 2], ["mul", ["i", 3], ["i", 4]]]), 14)
    def test_subtraction(self):
        self.assertEqual(run(["sub", ["i", 2], ["i", 4]]), -2)
    def test_equality(self):
        self.assertIs(run(["eq", ["b", True], ["b", False]]), False)
    def test_lazy_branch(self):
        self.assertEqual(run(["if", ["b", True], ["i", 7], ["add", ["i", MAX], ["i", 1]]]), 7)
    def test_errors(self):
        cases = [
            (["i", True], "E_TYPE"),
            (["add", ["i", 1], ["b", True]], "E_TYPE"),
            (["if", ["b", True], ["i", 1], ["b", False]], "E_TYPE"),
            (["add", ["i", MAX], ["i", 1]], "E_OVERFLOW"),
            (["sub", ["i", MIN], ["i", 1]], "E_OVERFLOW"),
            (["unknown"], "E_NODE"),
            (["i"], "E_NODE"),
        ]
        for node, code in cases:
            with self.subTest(node=node), self.assertRaisesRegex(Invalid, code):
                run(node)
    def test_depth(self):
        node = ["i", 0]
        for _ in range(65):
            node = ["add", node, ["i", 1]]
        with self.assertRaisesRegex(Invalid, "E_LIMIT"):
            run(node)

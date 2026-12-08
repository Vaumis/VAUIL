import unittest
from compiler.optimizer import fold
from compiler.reference import run, Invalid, MAX

class OptimizerTests(unittest.TestCase):
    def test_fold(self):
        self.assertEqual(fold(["mul",["add",["i",2],["i",3]],["i",4]]),["i",20])
    def test_lazy(self):
        self.assertEqual(fold(["if",["b",True],["i",7],["div",["i",1],["i",0]]]),["i",7])
    def test_traps(self):
        for expr in [["add",["i",MAX],["i",1]],["div",["i",1],["i",0]]]:
            with self.assertRaises(Invalid):
                run(fold(expr))
    def test_binding(self):
        expr=["let","x",["add",["i",2],["i",3]],["mul",["var","x"],["i",4]]]
        self.assertEqual(run(expr),run(fold(expr)))

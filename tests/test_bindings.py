import unittest
from compiler.reference import run, Invalid, MIN

class BindingTests(unittest.TestCase):
    def test_binding(self):
        self.assertEqual(run(["let","x",["i",5],["add",["var","x"],["i",2]]]),7)
    def test_shadowing(self):
        self.assertEqual(run(["let","x",["i",5],["let","x",["add",["var","x"],["i",1]],["var","x"]]]),6)
    def test_unbound(self):
        with self.assertRaisesRegex(Invalid,"E_UNBOUND"):
            run(["let","x",["var","x"],["i",0]])
    def test_invalid_name(self):
        with self.assertRaisesRegex(Invalid,"E_NAME"):
            run(["var",[]])
    def test_division(self):
        for a,b,want in [(-7,3,-2),(7,-3,-2),(-7,-3,2),(7,3,2)]:
            self.assertEqual(run(["div",["i",a],["i",b]]),want)
    def test_division_errors(self):
        for a,b,code in [(1,0,"E_DIV_ZERO"),(MIN,-1,"E_OVERFLOW")]:
            with self.assertRaisesRegex(Invalid,code):
                run(["div",["i",a],["i",b]])

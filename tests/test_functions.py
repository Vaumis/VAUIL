import unittest
from compiler.reference import run, Invalid

class FunctionTests(unittest.TestCase):
    def test_call(self):
        self.assertEqual(run({"functions":[["double",[["x","I64"]],"I64",["add",["var","x"],["var","x"]]]],"entry":["call","double",["i",21]]}),42)
    def test_invalid_calls(self):
        for entry,code in [(["call","f"],"E_ARITY"),(["call","f",["b",True]],"E_TYPE"),(["call","g"],"E_FUNCTION")]:
            with self.assertRaisesRegex(Invalid,code):
                run({"functions":[["f",[["x","I64"]],"I64",["var","x"]]],"entry":entry})
    def test_recursion(self):
        with self.assertRaisesRegex(Invalid,"E_FUNCTION"):
            run({"functions":[["f",[],"I64",["call","f"]]],"entry":["call","f"]})
    def test_fuel(self):
        funcs=[["f0",[],"I64",["i",1]]]
        for i in range(1,15):
            prev="f"+str(i-1)
            funcs.append(["f"+str(i),[],"I64",["add",["call",prev],["call",prev]]])
        with self.assertRaisesRegex(Invalid,"E_FUEL"):
            run({"functions":funcs,"entry":["call","f14"]})

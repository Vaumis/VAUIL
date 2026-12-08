import unittest
from compiler.reference import run, Invalid
from compiler.module_revision import module_revision, replace_body

class ModuleRevisionTests(unittest.TestCase):
    def setUp(self):
        self.module = {"functions":[["f",[],"I64",["i",1]]],"entry":["call","f"]}
    def test_replace(self):
        new, head = replace_body(self.module,module_revision(self.module),"f",["i",2])
        self.assertEqual(run(new),2)
        self.assertEqual(run(self.module),1)
        self.assertEqual(head,module_revision(new))
    def test_invalid(self):
        with self.assertRaisesRegex(Invalid,"E_TYPE"):
            replace_body(self.module,module_revision(self.module),"f",["b",True])
    def test_stale(self):
        with self.assertRaisesRegex(Invalid,"E_CONFLICT"):
            replace_body(self.module,"stale","f",["i",2])
    def test_order(self):
        self.assertEqual(module_revision(self.module),module_revision({"entry":self.module["entry"],"functions":self.module["functions"]}))
    def test_no_execution(self):
        self.module["entry"] = ["div",["i",1],["i",0]]
        self.assertEqual(len(module_revision(self.module)),64)

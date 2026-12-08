import unittest
from compiler.reference import run, Invalid
from compiler.module_revision import module_revision, replace_body, merge_bodies

class MergeTests(unittest.TestCase):
    def setUp(self):
        self.base = {"functions":[["a",[],"I64",["i",1]],["b",[],"I64",["i",2]]],"entry":["add",["call","a"],["call","b"]]}
    def edit(self,name,value):
        return replace_body(self.base,module_revision(self.base),name,["i",value])[0]
    def test_disjoint(self):
        left,right=self.edit("a",10),self.edit("b",20)
        merged,head=merge_bodies(self.base,left,right)
        self.assertEqual(run(merged),30)
        self.assertEqual(run(self.base),3)
        self.assertEqual(head,module_revision(merged))
        self.assertEqual(merge_bodies(self.base,right,left),(merged,head))
    def test_conflict(self):
        with self.assertRaisesRegex(Invalid,"E_CONFLICT"):
            merge_bodies(self.base,self.edit("a",10),self.edit("a",20))
    def test_identical(self):
        left=self.edit("a",10)
        self.assertEqual(merge_bodies(self.base,left,left)[0],left)
    def test_shape(self):
        right=dict(self.base,entry=["i",0])
        with self.assertRaisesRegex(Invalid,"E_MERGE_SHAPE"):
            merge_bodies(self.base,self.base,right)

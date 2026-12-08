import json
import subprocess
import sys
import unittest

class CliTests(unittest.TestCase):
    def invoke(self, raw):
        p = subprocess.run([sys.executable, "-m", "compiler.reference"],
                           input=raw, capture_output=True, timeout=10)
        return p.returncode, json.loads(p.stdout)
    def test_success(self):
        self.assertEqual(self.invoke(b'["i",42]'), (0, {"ok": True, "value": 42}))
    def test_invalid_json(self):
        self.assertEqual(self.invoke(b'{'), (1, {"ok": False, "code": "E_INPUT"}))
    def test_invalid_utf8(self):
        self.assertEqual(self.invoke(b'\xff'), (1, {"ok": False, "code": "E_INPUT"}))
    def test_input_limit(self):
        self.assertEqual(self.invoke(b' ' * 262145), (1, {"ok": False, "code": "E_LIMIT"}))

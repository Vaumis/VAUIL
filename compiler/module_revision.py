"""Experimental module-level optimistic edits."""
import hashlib
import json
from copy import deepcopy
from compiler.reference import validate_module, Invalid

def module_revision(module):
    if not isinstance(module, dict):
        raise Invalid("E_MODULE")
    validate_module(module)
    raw = json.dumps(module, sort_keys=True, separators=(",", ":"), ensure_ascii=True, allow_nan=False).encode("ascii")
    return hashlib.sha256(b"VAUIL-module-v0\x00" + raw).hexdigest()

def replace_body(module, base, name, body):
    if module_revision(module) != base:
        raise Invalid("E_CONFLICT")
    candidate = deepcopy(module)
    for decl in candidate["functions"]:
        if decl[0] == name:
            decl[3] = deepcopy(body)
            return candidate, module_revision(candidate)
    raise Invalid("E_FUNCTION")

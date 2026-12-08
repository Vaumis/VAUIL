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

def merge_bodies(base, left, right):
    """Three-way merge of body-only changes; no automatic semantic equivalence."""
    for module in (base, left, right):
        module_revision(module)
    def shape(module):
        return [d[:3] for d in module["functions"]], module["entry"]
    if shape(base) != shape(left) or shape(base) != shape(right):
        raise Invalid("E_MERGE_SHAPE")
    candidate = deepcopy(base)
    for dst, original, a, b in zip(candidate["functions"], base["functions"], left["functions"], right["functions"]):
        old, x, y = original[3], a[3], b[3]
        if x == y or y == old:
            dst[3] = deepcopy(x)
        elif x == old:
            dst[3] = deepcopy(y)
        else:
            raise Invalid("E_CONFLICT")
    return candidate, module_revision(candidate)

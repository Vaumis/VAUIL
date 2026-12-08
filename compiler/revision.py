"""Experimental optimistic revision protocol for validated reference IR."""
import hashlib
import json
from copy import deepcopy
from compiler.reference import validate, Invalid

def canonical(expression):
    validate(expression)
    return json.dumps(expression, ensure_ascii=True, separators=(",", ":"), allow_nan=False).encode("ascii")

def revision(expression):
    return hashlib.sha256(b"VAUIL-expression-v0\x00" + canonical(expression)).hexdigest()

def replace(expression, base, path, replacement):
    """Replace a subtree atomically; paths are positional, not stable IDs."""
    if revision(expression) != base:
        raise Invalid("E_CONFLICT")
    if not isinstance(path, list) or len(path) > 64:
        raise Invalid("E_PATH")
    candidate = deepcopy(expression)
    cursor = candidate
    for i in path:
        if type(i) is not int or not isinstance(cursor, list) or i < 1 or i >= len(cursor):
            raise Invalid("E_PATH")
        cursor = cursor[i]
    if not isinstance(cursor, list):
        raise Invalid("E_PATH")
    if not path:
        candidate = deepcopy(replacement)
    else:
        parent = candidate
        for i in path[:-1]:
            parent = parent[i]
        parent[path[-1]] = deepcopy(replacement)
    validate(candidate)
    return candidate, revision(candidate)

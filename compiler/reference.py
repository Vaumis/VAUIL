"""Experimental VAUIL expression semantics; not a production compiler."""
import json
import sys
import re

MIN, MAX = -(2**63), 2**63-1

class Invalid(ValueError):
    pass

def checked(n):
    if not MIN <= n <= MAX:
        raise Invalid("E_OVERFLOW")
    return n

def validate(node, depth=0, budget=None, env=None):
    if env is None:
        env = {}
    if budget is None:
        budget = [4096]
    budget[0] -= 1
    if depth > 64 or budget[0] < 0:
        raise Invalid("E_LIMIT")
    if not isinstance(node, list) or not node or not isinstance(node[0], str):
        raise Invalid("E_NODE")
    op = node[0]
    arity = {"i": 2, "b": 2, "add": 3, "sub": 3, "mul": 3, "eq": 3, "if": 4, "div": 3, "let": 4, "var": 2}
    if op not in arity or len(node) != arity[op]:
        raise Invalid("E_NODE")
    if op == "i":
        if type(node[1]) is not int:
            raise Invalid("E_TYPE")
        checked(node[1])
        return "I64"
    if op == "b":
        if type(node[1]) is not bool:
            raise Invalid("E_TYPE")
        return "Bool"
    if op in ("let", "var"):
        name = node[1]
        if not isinstance(name, str) or not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]{0,63}", name):
            raise Invalid("E_NAME")
        if op == "var":
            if name not in env:
                raise Invalid("E_UNBOUND")
            return env[name]
        typ = validate(node[2], depth+1, budget, env)
        return validate(node[3], depth+1, budget, {**env, name: typ})
    types = [validate(x, depth+1, budget, env) for x in node[1:]]
    if op == "if":
        if types[0] != "Bool" or types[1] != types[2]:
            raise Invalid("E_TYPE")
        return types[1]
    if op == "eq":
        if types[0] != types[1]:
            raise Invalid("E_TYPE")
        return "Bool"
    if types != ["I64", "I64"]:
        raise Invalid("E_TYPE")
    return "I64"

def evaluate(node, env=None):
    if env is None:
        env = {}
    op = node[0]
    if op in ("i", "b"):
        return node[1]
    if op == "var":
        return env[node[1]]
    if op == "let":
        value = evaluate(node[2], env)
        return evaluate(node[3], {**env, node[1]: value})
    if op == "if":
        return evaluate(node[2] if evaluate(node[1], env) else node[3], env)
    a, b = evaluate(node[1], env), evaluate(node[2], env)
    if op == "eq":
        return a == b
    if op == "add":
        return checked(a+b)
    if op == "sub":
        return checked(a-b)
    if op == "div":
        if b == 0:
            raise Invalid("E_DIV_ZERO")
        q = abs(a) // abs(b)
        return checked(-q if (a < 0) != (b < 0) else q)
    return checked(a*b)

def run(node):
    validate(node)
    return evaluate(node)

def main():
    try:
        raw = sys.stdin.buffer.read(262145)
        if len(raw) > 262144:
            raise Invalid("E_LIMIT")
        print(json.dumps({"ok": True, "value": run(json.loads(raw))}))
        return 0
    except (ValueError, RecursionError) as exc:
        print(json.dumps({"ok": False, "code": str(exc) if isinstance(exc, Invalid) else "E_INPUT"}))
        return 1

if __name__ == "__main__":
    sys.exit(main())

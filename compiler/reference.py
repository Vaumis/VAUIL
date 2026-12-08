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

def validate(node, depth=0, budget=None, env=None, funcs=None):
    if funcs is None:
        funcs = {}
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
    if op == "call":
        if len(node) < 2 or not isinstance(node[1], str) or node[1] not in funcs:
            raise Invalid("E_FUNCTION")
        params, result, _ = funcs[node[1]]
        if len(node) != len(params)+2:
            raise Invalid("E_ARITY")
        if [validate(x, depth+1, budget, env, funcs) for x in node[2:]] != [t for _,t in params]:
            raise Invalid("E_TYPE")
        return result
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
        typ = validate(node[2], depth+1, budget, env, funcs)
        return validate(node[3], depth+1, budget, {**env, name: typ}, funcs)
    types = [validate(x, depth+1, budget, env, funcs) for x in node[1:]]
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

def evaluate(node, env=None, funcs=None, fuel=None):
    if funcs is None:
        funcs = {}
    if fuel is None:
        fuel = [10000]
    fuel[0] -= 1
    if fuel[0] < 0:
        raise Invalid('E_FUEL')
    if env is None:
        env = {}
    op = node[0]
    if op in ("i", "b"):
        return node[1]
    if op == "call":
        params, _, body = funcs[node[1]]
        values = [evaluate(x, env, funcs, fuel) for x in node[2:]]
        return evaluate(body, dict(zip((n for n,_ in params), values)), funcs, fuel)
    if op == "var":
        return env[node[1]]
    if op == "let":
        value = evaluate(node[2], env, funcs, fuel)
        return evaluate(node[3], {**env, node[1]: value}, funcs, fuel)
    if op == "if":
        return evaluate(node[2] if evaluate(node[1], env, funcs, fuel) else node[3], env, funcs, fuel)
    a, b = evaluate(node[1], env, funcs, fuel), evaluate(node[2], env, funcs, fuel)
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

def validate_module(node):
    if not isinstance(node, dict):
        validate(node)
        return {}
    if set(node) != {"functions", "entry"} or not isinstance(node["functions"], list):
        raise Invalid("E_MODULE")
    funcs = {}
    budget = [4096]
    def name_ok(n):
        return isinstance(n, str) and re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]{0,63}", n)
    if len(node["functions"]) > 32:
        raise Invalid("E_LIMIT")
    for decl in node["functions"]:
        if not isinstance(decl, list) or len(decl) != 4:
            raise Invalid("E_MODULE")
        name, params, result, body = decl
        if not name_ok(name) or name in funcs:
            raise Invalid("E_NAME")
        if not isinstance(params, list) or len(params) > 16 or result not in ("I64", "Bool"):
            raise Invalid("E_TYPE")
        env = {}
        for p in params:
            if not isinstance(p, list) or len(p) != 2 or not name_ok(p[0]) or p[0] in env or p[1] not in ("I64", "Bool"):
                raise Invalid("E_TYPE")
            env[p[0]] = p[1]
        if validate(body, budget=budget, env=env, funcs=funcs) != result:
            raise Invalid("E_TYPE")
        funcs[name] = (params, result, body)
    validate(node["entry"], budget=budget, funcs=funcs)
    return funcs

def run(node):
    funcs = validate_module(node)
    return evaluate(node["entry"] if isinstance(node, dict) else node, funcs=funcs)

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

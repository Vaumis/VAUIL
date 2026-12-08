"""Conservative constant folding for validated expression IR."""
from compiler.reference import validate, run, Invalid

def fold(expression):
    validate(expression)
    def visit(n):
        op = n[0]
        if op in ("i", "b", "var"):
            return n[:]
        if op == "let":
            return [op, n[1], visit(n[2]), visit(n[3])]
        if op == "if":
            cond = visit(n[1])
            if cond[0] == "b":
                return visit(n[2] if cond[1] else n[3])
            return [op, cond, visit(n[2]), visit(n[3])]
        a,b = visit(n[1]),visit(n[2])
        candidate = [op,a,b]
        if a[0] in ("i","b") and b[0] in ("i","b"):
            try:
                value = run(candidate)
            except Invalid:
                return candidate
            return ["b" if type(value) is bool else "i",value]
        return candidate
    result = visit(expression)
    validate(result)
    return result

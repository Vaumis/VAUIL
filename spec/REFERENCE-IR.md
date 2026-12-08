# Experimental reference IR v0
This JSON representation is a test adapter, not the final language syntax or canonical IR.
A program is a single expression. Nodes are arrays: ["i", integer], ["b", boolean], ["add", a, b], ["sub", a, b], ["mul", a, b], ["eq", a, b], ["if", condition, yes, no].
Integers are signed 64-bit. Boolean and integer types are distinct. Arithmetic is checked. Equality requires equal operand types. Both branches must type-check and have the same type; only the selected branch executes. Evaluation is left-to-right. Unknown nodes and incorrect arity are rejected. The prototype limits depth to 64 and nodes to 4096. Effects, stable identities and canonical serialization remain unimplemented.

## Lexical bindings and division
`["let", name, initializer, body]` evaluates the initializer once in the outer scope, then binds its type and value immutably in the body. Shadowing is permitted. `["var", name]` resolves the nearest binding; unbound names fail validation with E_UNBOUND. Names are ASCII identifiers of 1–64 characters; invalid names fail with E_NAME. `["div", a, b]` requires I64 operands and truncates toward zero, traps on zero with E_DIV_ZERO and on signed overflow with E_OVERFLOW.

## Modules
A module is an object with exactly `functions` and `entry`. Functions are ordered declarations `[name, [[parameter, type], ...], returnType, body]`. Only previously declared functions may be called, preventing recursion. Names are unique within their respective declaration or parameter scope. Calls `["call", name, ...args]` check arity and types, evaluate arguments left to right, and execute in an isolated parameter scope. Maximum 32 functions and 16 parameters per function. The 4096-node validation budget is shared across all bodies and entry. Execution consumes one unit of fuel per evaluated node, with a 10000-unit budget and E_FUEL on exhaustion. Host stack exhaustion remains a prototype limitation.

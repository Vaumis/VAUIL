# Experimental reference IR v0
This JSON representation is a test adapter, not the final language syntax or canonical IR.
A program is a single expression. Nodes are arrays: ["i", integer], ["b", boolean], ["add", a, b], ["sub", a, b], ["mul", a, b], ["eq", a, b], ["if", condition, yes, no].
Integers are signed 64-bit. Boolean and integer types are distinct. Arithmetic is checked. Equality requires equal operand types. Both branches must type-check and have the same type; only the selected branch executes. Evaluation is left-to-right. Unknown nodes and incorrect arity are rejected. The prototype limits depth to 64 and nodes to 4096. Functions, effects, stable identities and canonical serialization remain unimplemented.

## Lexical bindings and division
`["let", name, initializer, body]` evaluates the initializer once in the outer scope, then binds its type and value immutably in the body. Shadowing is permitted. `["var", name]` resolves the nearest binding; unbound names fail validation with E_UNBOUND. Names are ASCII identifiers of 1–64 characters; invalid names fail with E_NAME. `["div", a, b]` requires I64 operands and truncates toward zero, traps on zero with E_DIV_ZERO and on signed overflow with E_OVERFLOW.

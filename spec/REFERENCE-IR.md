# Experimental reference IR v0
This JSON representation is a test adapter, not the final language syntax or canonical IR.
A program is a single expression. Nodes are arrays: ["i", integer], ["b", boolean], ["add", a, b], ["sub", a, b], ["mul", a, b], ["eq", a, b], ["if", condition, yes, no].
Integers are signed 64-bit. Boolean and integer types are distinct. Arithmetic is checked. Equality requires equal operand types. Both branches must type-check and have the same type; only the selected branch executes. Evaluation is left-to-right. Unknown nodes and incorrect arity are rejected. The prototype limits depth to 64 and nodes to 4096. Functions, division, effects, stable identities and canonical serialization remain unimplemented.

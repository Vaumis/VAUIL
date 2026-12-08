# VAUIL Core — draft 0.1
Status: experimental proposal, not a stable specification.

## Semantic kernel
A module contains named functions with typed parameters, return types and explicit effect sets. The initial kernel supports Bool, I64, immutable local bindings, conditionals, calls and return. I64 arithmetic is checked; overflow and division by zero trap deterministically. Evaluation is left-to-right. No implicit coercions. Recursion and loops are deferred in the first executable subset.

## Effects
Pure functions cannot invoke effectful operations. Effect sets propagate through calls. AI inference, filesystem, network and clock are distinct proposed effects. The initial interpreter denies all external effects. Future capabilities must be explicitly granted by the host, not inferred from source text.

## Semantic IR
Nodes carry kind, typed operands, result type, source span and stable logical identity. Identity is not a content hash; revisions have separate hashes. Canonical serialization must specify ordering, encoding and versioning. Reject malformed IR before execution. Multi-agent edits use base revisions and conflict detection.

## Acceptance
Implement positive and negative conformance cases for each rule. Source syntax remains experimental until token and correctness measurements are available.

# Architecture — proposal
Source adapters -> parser -> typed semantic IR -> verifier -> reference interpreter -> native backend (future).

The reference interpreter is the semantic oracle, not the performance target. Start with a small dependency-free implementation; evaluate Rust for the production compiler through an RFC. Keep diagnostics machine-readable with stable codes, spans and expected types.

Interop: begin with C ABI, explicit layout, ownership and lifetimes. Foreign code is untrusted; unsafe operations require explicit boundaries. Zero-copy is conditional on compatible representation and lifetime. Managed runtimes and remote calls may incur conversion or transport costs.

AI integration: typed requests and validated responses, explicit budgets, provider-neutral adapters, optional recorded replay. No inference required for ordinary deterministic programs.

Security: deny-by-default host access, bounded execution, validation of all external IR, fuzz parser and verifier, test malformed inputs. No claims of sandbox isolation until tested.

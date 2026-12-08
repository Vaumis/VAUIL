# RFC 0005 — Native performance architecture
Status: proposed implementation strategy; standalone and high performance are owner requirements.
## Pipeline
Validated semantic graph -> typed CFG/SSA -> verified optimization passes -> target lowering -> machine code -> object/executable writer and bundled linker.
Evaluate LLVM, Cranelift and direct machine-code emission with equivalent workloads before selecting a production backend. Rust and C++ are bootstrap candidates; assembly is reserved for measured hot paths. No external developer toolchain may be required by the installed distribution.
## Semantics
Preserve checked arithmetic, evaluation order, traps and explicit effects. No silent undefined behavior or fast-math assumptions. Optimizations require differential tests against the reference interpreter. Unsafe operations require explicit boundaries.
## Targets
Start with x86-64 and ARM64 on Windows, Linux and macOS; RISC-V is a later candidate. Native ABI, SIMD, LTO, incremental compilation and profile-guided optimization are staged capabilities, not current claims.
## Evidence
Measure cold/warm compile latency, execution throughput, peak RSS, executable size and AI task token consumption separately. Compare optimized C/C++, Rust and Zig with equivalent semantics and documented flags. Record hardware, toolchain, raw samples, correctness and uncertainty. No superiority claim without reproducible evidence.

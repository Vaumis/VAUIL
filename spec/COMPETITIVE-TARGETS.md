# Competitive engineering objectives

Owner direction: VAUIL must pursue leading performance, power, breadth and AI developer efficiency while remaining independently usable.

## Requirements
- Native standalone compiler and supported executables; optional foreign runtimes must not become mandatory core dependencies.
- Prioritize C ABI, static/dynamic linking, explicit ownership and zero-copy where compatible; then C++, Rust, managed runtimes and WebAssembly bridges. Publish supported compatibility matrices, licensing constraints, ABI and security boundaries.
- Preserve checked semantics, deterministic pure execution and explicit effects. Never silently trade correctness or security for benchmark scores.
- Target CPU, SIMD, GPU and NPU via appropriate native backends and existing libraries. Treat each target as unsupported until verified.
- Measure runtime throughput, tail latency, peak memory, binary size, cold and incremental compilation, AI tokens including repair, task correctness, and interoperability overhead.
- Compare equivalent workloads and semantics with C, C++, Rust, Zig and relevant domain baselines; publish hardware, compiler versions, flags, repetitions and reproducible scripts. Report regressions and losses as well as wins.
- Prioritize usable end-to-end compiler and C ABI interoperability before speculative micro-optimization. Require execution tests and clean-system installation evidence before release claims.

## Acceptance policy
Leadership across workloads is an aspiration, not a proven universal property. No claim of fastest, strongest, complete library compatibility, or zero overhead without workload-specific evidence. Conflicting objectives require explicit trade-offs. Initial milestones are gated by demonstrated correctness, native execution, and integration rather than dates alone.

# VAUIL native backend experiment

This dependency-free Rust bootstrap crate is a pre-alpha engineering
experiment, not the production compiler or a backend selection decision.
Build-time Rust is required; future shipped VAUIL binaries should not require
Rust. No performance superiority or production security claim is made.

## Current experimental scope

- Checked I64 arithmetic, SSA lowering, register allocation and native machine
  code emission. The reference interpreter remains the semantic oracle.
- Fixed-address, standalone ELF64 output on Linux x86-64, including separated
  RX/R/RW mappings, zero-filled BSS and explicitly non-executable stack.
- Restricted static linking of ELF64 objects and explicitly selected regular
  short-name Unix archives, up to 64 objects, with ordinary and compiler-split
  text/constant/data/BSS sections.
- Explicit function/data exports and imports; bound-checked transactional
  relocations (R_X86_64_64, PC32, direct PLT32, static GOTPCREL variants).
  Static GOT and relocated RELRO data live in read-only pages from first
  execution. Mergeable constants are retained, not deduplicated.
- Experimental host shared-library bridge on Linux x86-64 GNU. Uses the OS
  dynamic loader, not a custom ELF dynamic loader or standalone dynamic ELF
  generator. Loads one trusted absolute file path with eager local resolution;
  allows a manifest of at most 64 named scalar functions, each with 0–8
  int64_t arguments and an int64_t return. Borrowed resolved functions can be
  reused without name lookup. Dependency definitions are not accepted as the
  chosen library's selected symbols.

All of these are limited research interfaces. They do not yet form a stable
VAUIL source-language toolchain or full C ABI.

## Tests

```sh
cargo test --manifest-path native/Cargo.toml
```

The CI native matrix builds/tests on Linux, Windows and macOS; actual
generated ELF execution, C object/archive fixtures and host shared-library
fixtures are gated to their supported Linux target. C compiler and archive
tools are **development fixture dependencies**, not a requirement for using
the existing static linker APIs on precompiled supported objects. The host
shared-library bridge relies on the platform loader and libdl.

## Trust boundary

Foreign machine code runs with the process's permissions. Loading a shared
object can run constructors and load dependencies before symbol checks; closing
it can run finalizers. RTLD_LOCAL, an absolute canonical path, a symbol
manifest and dladdr origin checks do not provide isolation, authenticate code,
pin file identity, or verify a C signature. The host must explicitly trust the
library, its dependency graph, location and loader environment. Shared loading
and every native call are unsafe APIs. A borrowed symbol is tied to the
library's lifetime; the bridge claims no thread safety. Use a separate
restricted process for genuinely untrusted components (not implemented here).

## Outstanding work

Full source language and stable ABI, dynamic executable generation, additional
targets, weak/common symbols, TLS, general relocations, code signing and
provenance, untrusted-code isolation, fuzzing, and independent performance
comparison (including evaluation of LLVM/Cranelift vs direct emission).

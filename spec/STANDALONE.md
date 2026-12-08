# Standalone distribution — mandatory release requirements

Owner requirement: final VAUIL must be standalone.

- Ship native compiler, CLI, runtime, standard library and package tooling for Windows, Linux and macOS without requiring users to install Python, Rust, Node.js, JVM, .NET or another language toolchain.
- Core local compilation and execution must work offline without accounts, API keys or cloud services.
- Provide self-contained native executable output for supported pure programs; bundle required VAUIL runtime components where applicable. OS kernel/system ABI dependencies are allowed and must be documented. Explicit external libraries, drivers and AI providers may introduce opt-in dependencies; never silently require them.
- Build-time implementation dependencies are distinct from end-user dependencies. Rust is a candidate bootstrap implementation, not a mandated final implementation. Self-hosting is a proposed long-term milestone, subject to review.
- Python reference interpreter remains research/test-only and must not be required by production installation or execution.
- Release gate: clean supported OS installations, no developer toolchains installed, offline install/compile/run/test checks, dependency inventory and reproducible release evidence. No standalone claim until these gates pass.

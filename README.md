# VAUIL | وائویل

**VAUMIS Intelligence Language** — an AI-native programming language research project.

VAUIL aims to improve software development by AI agents through typed semantics, explicit effects, verifiable contracts and measurable token efficiency, while remaining accessible to humans.

[![Reference conformance](https://github.com/Vaumis/VAUIL/actions/workflows/conformance.yml/badge.svg)](https://github.com/Vaumis/VAUIL/actions/workflows/conformance.yml)

## Status
Pre-alpha. The experimental reference interpreter supports checked I64 arithmetic, booleans and conditional expressions. No stable syntax, native compiler, production security guarantee or demonstrated token advantage yet.

## Try the reference interpreter
Requires Python 3.11 or newer. From the repository root run `python -m compiler.reference`, enter `["add",["i",2],["i",3]]`, then signal EOF (Ctrl-D on Unix; Ctrl-Z then Enter on Windows). Expected result: `{"ok": true, "value": 5}`.

Run tests: `python -m unittest discover -s tests -v`.

## Design and participation
- [Foundation](docs/FOUNDATION.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Core draft](spec/CORE.md)
- [Reference IR](spec/REFERENCE-IR.md)
- [Evaluation protocol](benchmarks/PROTOCOL.md)
- [Roadmap](ROADMAP.md)
- [Agent contribution rules](AGENTS.md)

## Licensing
Apache-2.0 is proposed. Public visibility alone does not grant an open-source license; formal licensing is pending.

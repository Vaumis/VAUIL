# VAUIL — Engineering Foundation

VAUIL (وائویل) is an open-source, AI-native general-purpose programming language initiated by VAUMIS. Its primary design audience is AI software developers, while remaining accessible to humans.

Status: pre-alpha research; no implemented language or performance claims yet.

## Design invariants
- Deterministic programs execute independently of AI providers.
- Probabilistic AI operations are explicit effects with bounded resources and auditable inputs and outputs.
- A canonical typed semantic IR supports stable identities, structural edits and multi-agent collaboration.
- Capability-based access, explicit trust boundaries and verifiable contracts are design goals.
- Interoperability uses native ABIs and zero-copy where ownership, layout and lifetime permit; bridges must disclose overhead.
- No mandatory commercial service, telemetry or VAUMIS account.

## Research gates
1. Compare candidate syntax and semantic encodings across multiple tokenizers and models using equivalent tasks, correctness and total interaction cost.
2. Specify grammar, typing, effects, memory and operational semantics before stabilizing syntax.
3. Build a minimal reference implementation with deterministic execution and negative conformance tests.
4. Evaluate native ABI interoperability, safety and reproducible performance.
5. Publish results, limitations and RFCs before claiming advantages.

## Public contribution
Do not publish credentials, private infrastructure or customer data. AI-generated contributions require the same review and tests as human contributions. Architectural decisions must be recorded with alternatives, evidence and acceptance criteria.

License proposal: Apache-2.0; repository license must be verified before distribution.

## Mandatory AI communication invariant
VAUIL must provide a provider-neutral typed semantic communication protocol for AI-to-AI collaboration, independent of model training, transport and commercial services. Deterministic validation, explicit inference effects, host-enforced permissions, provenance, bounded resources and interoperability with existing protocols are mandatory. See RFC 0007. Wire encoding remains experimental.

# Evaluation protocol
Compare equivalent tasks in VAUIL and baseline languages (Python, Rust, TypeScript). Freeze task specifications, test suites, model versions, tokenizer versions, prompts, budgets and sampling settings before runs. Include both text and structured IR variants.

Measure total input/output tokens including tool calls, repair attempts and context; first-pass and final test pass rates; latency, cost, compilation time, runtime and peak memory. Report failures and timeouts. Separate model-specific results from language-level conclusions. Use paired tasks and repeated trials, report uncertainty and publish reproducible scripts and raw non-sensitive data. Do not count compressed text as an improvement if correctness or maintainability declines.

Initial task families: checked arithmetic, typed branching, data transformations, API boundary validation, multi-agent edits and cross-language calls.

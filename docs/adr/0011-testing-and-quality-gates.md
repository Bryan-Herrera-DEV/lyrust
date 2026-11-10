# ADR-0011: Testing and Quality Gates

- Status: Proposed
- Date: 2026-12-03
- Deciders: Lyrust maintainers (pending review)

## Context

Lyrust's risk is concentrated in timing logic, parsers of untrusted input,
cross-context messaging and supply-chain exposure. Quality has to be enforced
by automation that developers, agents and CI run identically. Phase 0 created
that automation; this ADR records what exists and what is planned.

## Decision drivers

- Local commands and CI must be the same commands. No CI-only magic.
- Fail fast and clearly; never fake success.
- Tests must assert behaviour, not just execute lines.
- Supply-chain controls must be in place before dependencies arrive.

## Considered options

1. **`just` recipes as the single entry point, with CI calling the recipes
   (chosen).**
   - Pros: parity between local and CI runs; discoverable (`just --list`);
     cross-platform (PowerShell on Windows); tool pins in one file.
   - Cons: an extra tool to install (`just`).
2. **Raw cargo and pnpm commands in CI YAML.**
   - Pros: no extra tool.
   - Cons: commands drift between docs, local habits and CI.
3. **cargo-make or npm scripts as the orchestrator.**
   - Pros: no new binary for one ecosystem.
   - Cons: biased toward one ecosystem; worse ergonomics across Rust and JS.

## Decision

Adopt option 1. The gates below **exist and pass today**:

| Gate | Recipe | Tooling |
| --- | --- | --- |
| Formatting | `just fmt-check` | rustfmt (style edition 2024) |
| Lint | `just lint` | Clippy `-D warnings`, `pedantic`, deny `unwrap_used`/`expect_used`/`panic`/`todo`/`dbg_macro` outside tests; native and `wasm32` |
| Architecture | `just lint` (`cargo xtask arch`) | layer and allowlist rules (ADR-0002) |
| Tests | `just test` | cargo-nextest plus doctests; `proptest` property tests |
| Coverage | `just coverage` | cargo-llvm-cov, line coverage of at least 90% on `lyrust-domain` (currently 98.39%) |
| Docs | `just docs` | rustdoc with `-D warnings` |
| WASM | `just check-wasm` | release build for `wasm32-unknown-unknown` |
| Aggregate | `just check` | fmt-check, lint, test, check-wasm, docs |
| Dependencies | `just audit-deps` | cargo-deny (advisories, licenses, bans, sources) and cargo-audit `--deny warnings` |
| Workflows | `just audit-workflows` | zizmor |
| Secrets | `just scan-secrets` | gitleaks (full git history) |
| Environment | `just doctor`, `just bootstrap` | `cargo xtask doctor`; tool pins in the `justfile` |

**CI** (all actions pinned by commit SHA, `permissions: {}` at workflow level,
least privilege per job, `persist-credentials: false`, caches written only on
`main`):

- `ci.yml`:
  - `quality`: fmt, lint, docs, wasm.
  - `test`: matrix of `ubuntu-24.04`, `windows-2025` and `macos-15`.
  - `coverage`.
  - `ci-success`: an aggregator that serves as the single required check.
- `security.yml` (on pull requests, `main`, weekly, and manual):
  - cargo-deny and cargo-audit.
  - zizmor.
  - gitleaks: a checksum-verified 8.30.1 binary.
  - Trivy fs scan: `trivy-action` v0.36.0 pinned by SHA with Trivy v0.76.2
    pinned explicitly, because `trivy-action` tags were hijacked in March 2026
    (GHSA-69fq-xp46-6x23).
- `codeql.yml`: the `actions` language for now. `javascript-typescript` is
  added with the first TS package, and `rust` after its query pack is
  evaluated.

**Policy**: no `unsafe` (`forbid`); `#[allow]` requires a `reason`; coverage
thresholds may only go up; a failing gate is never disabled to make a build
pass.

**Planned additions** (each recipe is added only when its capability exists):

| Phase | Addition |
| --- | --- |
| 1 | `cargo-fuzz` targets for the LRC parser; Criterion benchmarks with a documented reference environment; sync contract tests |
| 2 | `wasm-bindgen-test` (`just test-wasm`); native-versus-WASM consistency tests; Vitest; bundle-size budget |
| 3 | Playwright and `web-ext` lifecycle tests on real Chrome and Firefox; manifest snapshot tests; storage migration tests |

## Consequences

### Positive

- One command (`just check`) predicts CI results.
- Supply-chain and workflow security are gated from the first commit.
- Clear signals: `doctor` reports missing tools instead of failing obscurely.

### Negative

- Strict Clippy (pedantic) costs some friction and occasional justified
  `allow`s.
- The three-OS test matrix uses more CI minutes. That is justified for
  portability, and can be revisited.
- CodeQL requires code scanning, which private repositories only get with
  GitHub Advanced Security.

### Risks and mitigations

- *Gaming coverage*: coverage is a floor, not a goal. Reviews check
  assertions, and property tests use independent oracles.
- *Tool pin drift between the justfile and CI*: CI installs tools from
  `just --evaluate ci_tools`, so there is one source of truth.

## Compliance and verification

- Branch protection requires `CI success` plus the security jobs (manual
  GitHub setup; see [quality gates](../engineering/quality-gates.md)).
- Phase 0 validation results are recorded in the backlog and phase report.

## Revisit triggers

- CI wall time exceeds 15 minutes for a typical pull request.
- A gate produces persistent false positives.
- Coverage tooling cannot measure WASM-specific code paths.

## References

- [Quality gates](../engineering/quality-gates.md)
- [Development guide](../engineering/development.md)
- [Supply chain](../security/supply-chain.md)
- ADR-0002, ADR-0012

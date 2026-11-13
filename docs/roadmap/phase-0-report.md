# Phase 0 report: engineering foundation

Date: 2026-12-03. Scope: browser only. Desktop is out of scope by product-owner
decision, so no Tauri, desktop code, native harness or ADR-0006 content.

## 1. Repository assessment

- The starting directory was empty and not a git repository, so there were
  no existing changes to preserve. The repository is now initialized on
  branch `main` with no commits.
- Local tooling on Windows 11: rustup 1.29.3 (stable alias outdated at 1.84;
  1.100.1 installed for the pin), Node 24.16.0, pnpm 11.5.3 (switches itself
  to 11.29.0), Docker CLI 28.1.1 (daemon not running), gh CLI authenticated.
  `just`, cargo-deny, cargo-audit, cargo-llvm-cov and zizmor were missing.
  For validation they were built into a temporary directory; the global
  environment was not changed. Nix and gitleaks are not available.

## 2. Proposed architecture

A modular monolith with ports and adapters. A pure Rust core compiles to WASM
and runs in the extension background. TypeScript and Svelte handle
presentation only. See [architecture overview](../architecture/overview.md)
and [ADR-0001](../adr/0001-rust-core-and-platform-harnesses.md) and
[ADR-0002](../adr/0002-hexagonal-modular-architecture.md).

## 3. Explicit assumptions

| # | Assumption | Consequence if wrong |
| --- | --- | --- |
| A1 | Browser-only scope until the product owner says otherwise | Desktop needs ADR-0006 and a native harness |
| A2 | The repository will be hosted on GitHub | Workflows, Renovate and CodeQL need to be ported |
| A3 | No license has been chosen (all rights reserved) | Choose before any external contribution or store release (P0-L1) |
| A4 | Spotify lyrics sync stays prohibited without written authorization | Phase 4 is a compliance gate, not an implementation phase |
| A5 | Node 24 LTS is the build baseline, because AMO reviewers rebuild with Node 24 | Revisit if AMO moves to Node 26 |
| A6 | Only versions at least 7 days old are adopted | Urgent security fixes may need a documented exception |
| A7 | Phase 0 includes a small domain seed (validated identifiers) as a walking skeleton for the gates | Phase 1 may reshape it; nothing depends on it yet |

## 4. Technology compatibility assessment

See [technology-assessment.md](../engineering/technology-assessment.md).
Notable findings:

- TypeScript 7 (native compiler) is current, but tooling compatibility is
  unverified (decision P2-4).
- WXT is pre-1.0 and builds MV2 for Firefox unless `manifestVersion: 3` is set.
- Firefox has no MV3 background service worker; it uses an event page.
- pnpm 12 is a rewrite and is deferred.

## 5. Initial dependency graph (actual, `cargo tree`)

```text
lyrust-domain ── thiserror 2.0.21 ── thiserror-impl (proc-macro: proc-macro2, quote, syn 3, unicode-ident)
   └─ dev: proptest 1.12.0
xtask ── serde 1.0.229, serde_json 1.0.154   (tooling, never shipped)
```

31 crates in `Cargo.lock`. The JavaScript workspace has no dependencies yet.
The target crate graph is in the [overview](../architecture/overview.md#3-crate-map).

## 6. Minimal monorepo structure

Only components with real content exist: `crates/lyrust-domain`, `xtask`,
`docs`, `.github`, environment files and the pnpm workspace root. Layout and
purposes are in the [development guide](../engineering/development.md#4-repository-layout-phase-0).

## 7. Reproducible development configuration

Pinned versions: `rust-toolchain.toml` (1.100.1, rustfmt, clippy,
llvm-tools, wasm32), `.node-version` (24.23.0), `packageManager`
(pnpm 11.29.0), cargo tools in the justfile. Environments: Dev Container
(base image pinned by digest; Node.js and rustup verified by SHA-256) and a
Nix flake. `just doctor` reports drift.

## 8. CI foundation

- `ci.yml`: quality (fmt, Clippy native and wasm32, architecture, docs, wasm32
  build); tests on ubuntu-24.04, windows-2025 and macos-15; coverage gate;
  `CI success` aggregator.
- `security.yml`: cargo-deny and cargo-audit, zizmor, gitleaks, Trivy; weekly
  schedule.
- `codeql.yml`: Actions language.

All actions are SHA-pinned. Workflows default to `permissions: {}`, with
per-job least privilege. Pull requests never write caches.

## 9. Security policies

[SECURITY.md](../../SECURITY.md), [threat model](../security/threat-model.md),
[supply-chain policy](../security/supply-chain.md), `deny.toml`, the pnpm
supply-chain settings and the Renovate cooldown.

## 10. Proposed ADRs

ADR-0001 to 0005 and 0007 to 0012 are written with status *Proposed*.
ADR-0006 (Tauri) is reserved and deferred. See the [ADR index](../adr/README.md).

## 11. AGENTS.md

[AGENTS.md](../../AGENTS.md) covers hard rules, commands, and how to add
dependencies, crates and recipes. `CLAUDE.md` imports it.

## 12. Implementation backlog

See the [backlog](../roadmap/backlog.md): Phase 0 follow-ups, then Phases 1,
2, 3, 4 (gated) and 6.

## 13. Validation results (executed on 2026-12-03, Windows 11, Rust 1.100.1)

| Check | Result |
| --- | --- |
| `just doctor` | exit 0. All tools `[ ok ]`; `[warn]` Node 24.16.0 vs pinned 24.23.0; `[warn]` gitleaks not installed (optional locally) |
| `just check` | exit 0: fmt-check; Clippy `-D warnings` native and wasm32; `architecture: 2 workspace crates checked, no violations`; nextest **27 passed, 0 skipped**; doctests ok; wasm32 release build; rustdoc with `-D warnings` |
| `just coverage` | exit 0. `lyrust-domain` lines **98.39 %** (186 lines, 3 missed), regions 98.65 %, gate 90 % |
| `just audit-deps` | exit 0. `advisories ok, bans ok, licenses ok, sources ok`; cargo-audit found no vulnerabilities in 31 crates |
| `just audit-workflows` (zizmor 1.33.1) | exit 0. No findings; the pedantic persona also reports none |
| `just scan-secrets` | **Not executed.** gitleaks is not installed; the recipe fails with `could not find executable gitleaks`, as designed. CI runs it |
| Architecture check, negative test | Injecting `serde_json` into `lyrust-domain` failed with an allowlist violation (exit 1); the check passed after the revert |
| `tsconfig.base.json` | Compiles under TypeScript 6.0.3 and 7.0.2; a negative probe confirms `noUncheckedIndexedAccess` is active |
| `pnpm install` | pnpm 11.29.0, lockfile created, no unrecognized-setting warnings |
| Renovate config | `renovate-config-validator --strict` (44.263.5): validated successfully |

Not executed:

- GitHub Actions runs (no remote yet).
- Dev Container build (Docker daemon not running).
- Nix evaluation and `flake.lock` (Nix unavailable).
- gitleaks locally.
- Tests on Linux and macOS (CI matrix only).

## 14. Known blockers and risks

| Blocker | Impact | Next step |
| --- | --- | --- |
| Spotify prohibits syncing its recordings with lyrics | The headline integration cannot ship as conceived | P4-0 compliance gate. The product owner should decide on alternative authorized playback sources (PRD §8) |
| No license | Blocks external contributions and store releases | P0-L1 |
| No GitHub remote | CI unproven | P0-G1 to P0-G4 |
| CodeQL on a private repository needs GitHub Advanced Security | `codeql.yml` would fail | P0-G4 |
| Dev Container and Nix not validated | Reproducibility claims unproven | P0-E1, P0-E2 |
| Pre-1.0 WXT, TypeScript 7 tooling compatibility | Phase 2–3 churn | Exact pins; decision P2-4 |

## Deviations from the directive

| Directive item | Deviation | Reason |
| --- | --- | --- |
| Desktop (Tauri, `lyrust-native`, Phase 5) | Not implemented | Product-owner decision for this phase |
| `just dev*`, `just test-wasm` | Not created | Those capabilities do not exist yet; no placeholder recipes |
| Frontend CI, TypeScript dependencies | Deferred to Phase 2 | No TypeScript package exists; only the shared config was added and verified |
| Release Please, SBOM, provenance | Documented and planned, not configured | No distributable artifact exists yet |
| `scripts/` directory | Replaced by `xtask/` (Rust) | Cross-platform, typed and tested automation |
| Newest Node LTS (26) | Node 24 | AMO source-review reproducibility |
| Latest pnpm (12) | pnpm 11 | pnpm 12 is a recent rewrite; adopting it needs an ADR |

# Testing strategy and quality gates

Decision record: [ADR-0011](../adr/0011-testing-and-quality-gates.md).

## 1. Gates on every pull request

| Gate | Command | Blocking | Status |
| --- | --- | --- | --- |
| Formatting | `just fmt-check` | yes | ✅ active |
| Clippy, native and wasm32, `-D warnings` (pedantic; `unwrap`/`expect`/`panic`/`todo` denied outside tests) | `just lint` | yes | ✅ active |
| Architecture dependency rules | `cargo xtask arch` (in `just lint`) | yes | ✅ active |
| Unit, property and doc tests on Linux, Windows and macOS | `just test` | yes | ✅ active |
| Line coverage ≥ 90 % on critical crates | `just coverage` | yes | ✅ active (`lyrust-domain`: 98.39 %) |
| rustdoc warnings | `just docs` | yes | ✅ active |
| wasm32 release build | `just check-wasm` | yes | ✅ active |
| Advisories, licenses, bans, sources | `just audit-deps` | yes | ✅ active |
| Workflow SAST | `just audit-workflows` | yes | ✅ active |
| Secret scan | `just scan-secrets` (CI) | yes | ✅ active |
| Trivy filesystem scan | CI | yes | ✅ active |
| CodeQL | CI | yes (needs code scanning) | ⚠️ needs GitHub Advanced Security on private repositories |
| Extension type check (svelte-check, warnings are errors) and Vitest (36 tests) | `just check-ext` (in `just check`) | yes | ✅ active |
| Store builds and zips (Chrome, Edge, Firefox, plus sources) | `just zip-ext` | yes | ✅ active (CI artifact) |
| Mozilla add-on linter | `just lint-firefox` | yes (errors) | ✅ active: 0 errors, 1 documented warning |
| E2E in Playwright Chromium (9 tests, including mocked-Spotify sync) | `just test-e2e` | yes | ✅ active |
| WASM tests (`wasm-bindgen-test`) | — | — | 🟡 backlog (WASM is covered by E2E) |
| Firefox runtime E2E | — | — | 🟡 backlog P3-9 |
| Benchmarks and regression thresholds | — | — | 🟡 Phase 1 (Criterion); CI gating later |
| Fuzzing | — | — | 🟡 Phase 1 (cargo-fuzz, scheduled CI) |

`CI success` is the single required status check: it aggregates every CI job.

## 2. Test levels

| Level | Tooling | Introduced | Focus |
| --- | --- | --- | --- |
| Domain unit tests | `cargo nextest` | Phase 0 ✅ | Invariants, error cases, specific error variants |
| Property tests | proptest | Phase 0 ✅ | Validators against independent oracles; round-trips |
| Synchronization tests | nextest + fake clock | Phase 1 | Play/pause/seek/track change/stale snapshots on a deterministic clock |
| Parser tests | nextest, proptest, cargo-fuzz | Phase 1 | LRC edge cases, limits, malformed input, Unicode |
| Provider contract tests | Shared test suite run against every provider | Phase 1 | Mock and local providers satisfy the same contract |
| Application integration | nextest | Phase 1 | Use cases through ports, cancellation, generations |
| Protocol serialization | nextest + snapshot fixtures | Phase 2 | Versioned messages, unknown versions, error envelopes |
| WASM integration | wasm-bindgen-test (headless browsers) | Phase 2 | Native and WASM outputs match on the same fixtures |
| Browser lifecycle | Playwright (Chromium), web-ext (Firefox) | Phase 3 | Worker suspension, reload, storage corruption, SPA navigation |
| End-to-end | Playwright | Phase 3 | Overlay with the mock provider in real browsers |

## 3. Rules for meaningful tests

- Assert behavior, not execution. Check the specific error variant and the
  value, not just `is_err()`.
- Every bug fix adds a test that fails without the fix.
- Property tests use an **independent oracle**: the implementation under test
  never checks itself.
- Time-dependent code is tested only with an injected clock, never with sleeps.
- Coverage is a floor, not a goal. Do not add tests that only execute lines.
- Never skip or ignore a failing test to get green CI. Fix it or quarantine it
  with an issue link and an owner.

## 4. Performance budgets (proposed, not yet measured)

| Budget | Target | Measured in |
| --- | --- | --- |
| Sync accuracy under controlled conditions | ≤ 100 ms | Phase 1 (deterministic tests); Phase 3 (real browsers) |
| Sync processing p95 | < 2 ms on a documented reference machine | Phase 1 (Criterion) |
| Core WASM size, compressed | < 500 KB | Phase 2 (CI size report) |
| Overlay animation | 60 FPS where supported | Phase 3 |
| Idle CPU | No timers while paused or hidden | Phase 3 |

Measure before optimizing. Each benchmark records its environment
(CPU, OS, toolchain) alongside the result.

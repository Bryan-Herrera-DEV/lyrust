# ADR-0001: Rust Core and Platform Harnesses

- Status: Proposed
- Date: 2026-12-03
- Deciders: Lyrust maintainers (pending review)

## Context

Lyrust's most valuable and riskiest logic is platform-independent: lyrics
parsing (LRC), the lyrics document model, and the playback-position estimation
and active-line selection that keep lyrics in sync. It has to behave the same
in every browser target (Chrome, Edge and Firefox, all Manifest V3). It also
has to stay reusable by a future native host, although desktop work is
deferred by product-owner decision and out of scope.

Browsers only run JavaScript and WebAssembly. Each browser differs in its
extension APIs, its background lifecycle (a Chrome service worker versus a
Firefox event page), its storage and its permissions. Sync logic is
timing-sensitive: tests have to be deterministic, without a browser, a network
or a wall clock.

The toolchain is pinned to Rust 1.100.1, edition 2024, Cargo resolver 3, with
the `wasm32-unknown-unknown` target installed. wasm-bindgen 0.2.130 is the
current bridge release.

## Decision drivers

- One implementation of sync and parsing semantics, with no duplicated logic
  in TypeScript.
- Deterministic, fast tests that need no browser.
- Memory safety and explicit error handling for untrusted input (lyrics files).
- Keep platform-specific code small, explicit and swappable.
- Contributors need a reasonable learning curve.

## Considered options

1. **Rust core compiled to WASM, with thin per-platform harnesses (chosen).**
   - Pros: a single source of truth; strong typing and `proptest`/fuzzing for
     parsers; deterministic tests on the native toolchain; the core can be
     reused natively later without changes.
   - Cons: two languages in the repository; a WASM boundary to design (see
     ADR-0004); larger builds; fewer contributors know Rust.
2. **TypeScript only.**
   - Pros: one language; no WASM loader or CSP needs; the simplest browser
     integration.
   - Cons: weaker guarantees for parsers and integer time arithmetic; a future
     native host would have to reimplement or embed a JS runtime; the product
     directive mandates a Rust core.
3. **Rust core with the browser-specific logic also in Rust** (`web-sys`
   everywhere).
   - Pros: almost no TypeScript.
   - Cons: extension APIs (`chrome.*`/`browser.*`), WXT and Svelte live in
     JS; heavy `web-sys` bindings inflate the WASM size; browser differences
     leak into Rust.

## Decision

Adopt option 1:

- **Core crates** (`crates/lyrust-*`): pure Rust with no I/O, no clock, no
  browser API and no provider SDK. Phase 0 ships only `lyrust-domain`, which
  holds the validated `ProviderId` and `TrackId` as a walking skeleton.
- **Harnesses** are the outermost layer. They compose the core with
  platform adapters. The first harness will be the WASM boundary crate
  (`lyrust-wasm`, Phase 2), consumed by the WXT extension (ADR-0005).
- Platform behaviour (storage, messaging, timers, OAuth flows) stays in
  TypeScript adapters or harness crates behind explicit ports (ADR-0002,
  ADR-0007).
- A native/desktop harness is **deferred**. The core must stay
  native-compatible, but no `lyrust-native` crate or desktop work exists
  until desktop is back in scope (ADR-0006 is reserved).

```mermaid
flowchart LR
  subgraph Core[Rust core: pure]
    D[lyrust-domain] --> S[sync / lyrics: Phase 1]
  end
  S --> W[lyrust-wasm harness: Phase 2]
  W --> X[WXT extension: TS adapters, Svelte UI]
  S -.deferred.-> N[native harness: out of scope]
```

## Consequences

### Positive

- One implementation of the timing semantics, tested natively and quickly.
- Untrusted input is parsed in memory-safe code with resource limits.
- Platform differences are isolated and visible in code review.

### Negative

- Contributors need both Rust and TypeScript; CI covers both ecosystems.
- Every cross-boundary call costs serialization and copying (bounded by
  ADR-0004).
- The WASM artifact adds load time and needs `'wasm-unsafe-eval'` in the
  extension CSP.

### Risks and mitigations

- *Logic drifts into TypeScript*: reviews reject sync or parsing logic in TS,
  and the presentation layer only renders engine output.
- *The core accidentally depends on a platform crate*: `cargo xtask arch`
  rejects any non-allowlisted dependency in domain-layer crates (see
  [dependency rules](../architecture/dependency-rules.md)).

## Compliance and verification

- `just lint` runs `cargo xtask arch` and Clippy on native and `wasm32` targets.
- `just check-wasm` proves the core compiles for `wasm32-unknown-unknown`.
- The CI test matrix (Linux, Windows, macOS) proves native portability.

## Revisit triggers

- The WASM bundle exceeds its budget (500 KB compressed) and cannot be fixed.
- Profiling shows boundary overhead that blocks the 2 ms p95 sync budget.
- Desktop comes back into scope: write ADR-0006 and add a native harness.
- The Rust-in-browser ecosystem (wasm-bindgen) loses maintenance.

## References

- [Architecture overview](../architecture/overview.md)
- [Technology assessment](../engineering/technology-assessment.md)
- ADR-0002, ADR-0004, ADR-0005

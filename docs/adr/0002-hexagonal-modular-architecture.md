# ADR-0002: Hexagonal Modular Architecture

- Status: Proposed
- Date: 2026-12-03
- Deciders: Lyrust maintainers (pending review)

## Context

Lyrust integrates several external capabilities: playback sources (mock,
local, and possibly Spotify, subject to ADR-0009), lyrics sources (local LRC
files), clocks, storage, credentials and transport. It runs in several
browser contexts. These integrations have to be swappable and testable without
touching domain logic. The product directive asks for pragmatic Hexagonal
Architecture (Ports and Adapters) inside a modular monolith, with no
microservices and no needless crate fragmentation.

There is no backend. Everything ships in one browser extension, so
"modularity" means compile-time boundaries, not deployment units.

## Decision drivers

- The domain must not depend on browsers, WASM bindings, Spotify, HTTP or
  storage.
- Boundaries should be enforceable by machine, not just by convention.
- A crate needs a clear responsibility before it exists. Empty crates are
  not allowed.
- Changes should be small and reviewable.

## Considered options

1. **Hexagonal layers in a single Cargo workspace, enforced by an xtask
   (chosen).**
   - Pros: explicit dependency direction; compile-time isolation per crate;
     automated checks; one repository and one version.
   - Cons: some ceremony (port traits, composition roots); rules must be kept
     in sync with docs.
2. **A single crate with internal modules.**
   - Pros: least overhead; fast iteration.
   - Cons: `pub(crate)` cannot stop domain code from importing platform
     crates; boundaries erode silently; WASM-only dependencies leak into
     native tests.
3. **Fine-grained crates per concept** (a crate per entity or provider).
   - Pros: maximal isolation.
   - Cons: compile-time and maintenance overhead; the directive explicitly
     warns against excessive fragmentation.
4. **Layered architecture (UI → service → data) without ports.**
   - Pros: familiar.
   - Cons: services depend on concrete adapters; providers are hard to swap
     and mock; poor fit for multiple runtimes.

## Decision

Adopt option 1 with six layers. Dependencies point inward only:

| Layer | May depend on (workspace crates) | External deps |
| --- | --- | --- |
| Domain | Domain | explicit allowlist |
| Ports | Domain | explicit allowlist |
| Application | Domain, Ports | explicit allowlist |
| Adapter | Domain, Ports | any (reviewed) |
| Harness (composition roots, WASM boundary) | Domain, Ports, Application, Adapter | any (reviewed) |
| Tooling (`xtask`) | none | any |

```mermaid
flowchart TB
  H[Harness / composition root] --> A[Application]
  H --> AD[Adapters]
  A --> P[Ports]
  A --> D[Domain]
  AD --> P
  AD --> D
  P --> D
```

- Every workspace crate must be registered with a layer in `xtask/src/arch.rs`
  and in [dependency rules](../architecture/dependency-rules.md). An
  unregistered crate fails `just lint`.
- Dev-dependencies (for example `proptest`) are exempt. Build dependencies are
  checked.
- Crates are created only when their responsibility and boundary are
  justified. The target layout (`lyrust-ports`, `lyrust-application`,
  `lyrust-sync`, `lyrust-lyrics`, `lyrust-protocol`, `lyrust-wasm`) is a map,
  not a scaffold. Phase 0 contains only `lyrust-domain` and `xtask`.
- TypeScript code follows the same rule: browser adapters implement ports
  exposed by the WASM harness, and Svelte components render state without
  owning domain logic.

## Consequences

### Positive

- Domain and sync code is testable natively, without mocks of browser APIs.
- New providers are added as adapters without editing the domain.
- An architecture violation is a CI failure, not a review argument.

### Negative

- Port traits and composition roots add indirection for small features.
- The rule table needs maintenance; a new crate means updating code and docs.
- The xtask only checks Rust. TypeScript boundaries depend on review until a
  TS lint rule is added (backlog).

### Risks and mitigations

- *Over-abstraction*: add a port only for a real external capability with at
  least one adapter and one test double.
- *Rules drift from docs*: the xtask error message points to the rules doc,
  and both change in the same pull request.

## Compliance and verification

- `cargo xtask arch` (part of `just lint` and the CI `quality` job). A
  mutation check confirmed it rejects a forbidden dependency in
  `lyrust-domain`.
- `xtask` unit tests cover layer edges, allowlists, unregistered crates and
  stale rules.

## Revisit triggers

- The number of crates exceeds what the team can reason about (more than
  about 12), or build times regress noticeably.
- A legitimate dependency need contradicts the layer table, such as an
  adapter needing application services.
- TypeScript code grows enough to justify automated boundary lint (for
  example eslint import rules).

## References

- [Dependency rules](../architecture/dependency-rules.md)
- [Architecture overview](../architecture/overview.md)
- ADR-0001, ADR-0007

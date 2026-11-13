# Implementation backlog

Status: 2026-12-03, end of Phase 0. Desktop (former Phase 5) is **deferred**
by product decision and has no items here.

Each item lists acceptance criteria. Items are sized to fit one reviewable
pull request.

## Phase 0 follow-ups (owner action needed)

| ID | Item | Acceptance criteria |
| --- | --- | --- |
| P0-L1 | **Choose a project license** | `LICENSE` file added; `license` field in `[workspace.package]`; `deny.toml` `[licenses.private]` revisited. Store submission needs this |
| P0-G1 | Create the GitHub repository and push | CI, Security and CodeQL workflows run green on `main` |
| P0-G2 | Branch protection on `main` | Requires PRs, the `CI success` check and the Security jobs; linear history; no force pushes |
| P0-G3 | Install Renovate and enable private vulnerability reporting | Renovate onboarding PR merged; the Security tab accepts reports |
| P0-G4 | Decide on CodeQL | Repository public, or GitHub Advanced Security enabled, or `codeql.yml` removed (with the reason recorded) |
| P0-E1 | Validate the Dev Container | `docker build .devcontainer` succeeds; `just check` passes inside the container |
| P0-E2 | Generate and commit `flake.lock` | `nix flake lock`; `nix develop -c just check` passes on Linux or macOS |
| P0-R1 | Review and accept or amend ADRs 0001–0012 | Status changes from Proposed to Accepted (or Rejected/Superseded) |

## Phase 1: Domain and synchronization

| ID | Item | Acceptance criteria |
| --- | --- | --- |
| P1-1 | **Time model decision** (ms vs µs; signed offsets; saturating vs checked arithmetic) | ADR-0008 amended. Types `PlaybackPosition`, `SyncOffset`, `MonotonicInstant`, `MediaDuration` with validated constructors; overflow behavior specified and tested |
| P1-2 | Domain model: `Track`, `Artist`, `PlaybackState`, `PlaybackSnapshot`, `LyricsDocument`/`Line`/`Word`, `LyricsSource` (attribution, license, cache policy), `ProviderCapabilities`, `OverlaySettings` | Invalid states unrepresentable where practical; ≥ 90 % line coverage |
| P1-3 | Crate boundary decision: separate `lyrust-sync` / `lyrust-lyrics` or modules in `lyrust-domain` | Recorded in ADR-0002; `xtask` rules updated |
| P1-4 | LRC parser | Standard, `[mm:ss.xx]` / `[mm:ss.xxx]`, multiple timestamps per line, metadata tags, empty lines, Unicode; explicit limits (bytes, lines, timestamp bounds); errors with positions; never panics |
| P1-5 | Parser property tests and fuzz target | `proptest` round-trips; `cargo-fuzz` target with a seed corpus of **original** fixtures; scheduled fuzz CI job (Linux) |
| P1-6 | Synchronization specification (`docs/architecture/synchronization.md`) | Estimation formula, state machine, duplicate/missing timestamps, overlaps, negative offsets, out-of-order and stale events, defined behavior per case |
| P1-7 | Sync engine | Pure Rust; injectable clock; binary search for the active line; generation IDs; no allocation per tick; deterministic tests for every case in P1-6 |
| P1-8 | Ports: `PlaybackProvider`, `LyricsProvider`, `MonotonicClock`, `SettingsRepository`, `CredentialStore` (browser-compatible, no forced `Send`/`Sync`) | Provider contract test suite runnable against any implementation |
| P1-9 | `MockPlaybackProvider` (deterministic scripts: play, pause, seek, track change, disconnect) | Passes the contract suite |
| P1-10 | `LocalLyricsProvider` (user-supplied LRC) | Passes the contract suite; honors size limits |
| P1-11 | Criterion benchmarks | Tick and active-line lookup on 10k-line documents; results and environment recorded; budget N1 evaluated |
| P1-12 | Provider contracts document (`docs/architecture/provider-contracts.md`) | Capabilities, lifecycle, cancellation, error taxonomy |

## Phase 2: WebAssembly and playground

| ID | Item | Acceptance criteria |
| --- | --- | --- |
| P2-1 | `lyrust-protocol` | Versioned messages with request IDs and typed errors; serialization tests; unknown-version handling |
| P2-2 | `lyrust-wasm` harness | Narrow `wasm-bindgen` API; no panics across the boundary; size report in CI (budget < 500 KB compressed) |
| P2-3 | `test-wasm` recipe | `wasm-bindgen-test` in headless Chrome and Firefox; native and WASM produce the same results on shared fixtures |
| P2-4 | TypeScript toolchain decision (TS 6 vs 7) | Validated with `svelte-check` and WXT; recorded in an ADR |
| P2-5 | `packages/design-tokens`, `packages/ui` | Dark-first graphite + rust-orange palette; contrast checked for WCAG AA; reduced-motion support |
| P2-6 | `apps/playground` + `dev-playground` recipe | Mock playback drives the overlay through WASM; offset control; all states visible |
| P2-7 | Frontend CI job | pnpm install with frozen lockfile, type check, Vitest, playground build |

## Phase 3: Browser extensions

| ID | Item | Acceptance criteria |
| --- | --- | --- |
| P3-1 | WXT project with MV3 for Chrome/Edge (service worker) and Firefox (event page) | `dev-chrome`, `dev-firefox` recipes; per-browser artifacts from `wxt zip`, including the Firefox sources zip |
| P3-2 | Lifecycle | Listeners registered synchronously; lazy, idempotent WASM init; state recovered after worker termination (tested) |
| P3-3 | Messaging | Protocol validation at every boundary; sender checks; content scripts hold no credentials |
| P3-4 | Overlay host | Shadow DOM isolation; text-only rendering; SPA navigation and teardown handled; no changes to unrelated page behavior |
| P3-5 | Settings persistence | Versioned schema, migrations, corrupted-storage recovery tests; delete-all-data control |
| P3-6 | Manifest hardening | Minimal permissions and host permissions (documented); CSP `script-src 'self' 'wasm-unsafe-eval'`; Firefox `gecko.id` and `data_collection_permissions` |
| P3-7 | Browser tests | Playwright (Chromium) and web-ext (Firefox) lifecycle and E2E suites in CI |
| P3-8 | SBOM for extension artifacts | CycloneDX for Rust and JavaScript dependencies attached to CI artifacts |

## Phase 4: Spotify (compliance-gated)

| ID | Item | Acceptance criteria |
| --- | --- | --- |
| P4-0 | **Compliance gate** | Written answers from Spotify to the open questions in [spotify.md](../compliance/spotify.md); go/no-go recorded in ADR-0009. **No Spotify code before this** |
| P4-1 | If go: OAuth PKCE (S256), state validation, single-flight refresh, token storage in the background only | Tests for state mismatch, expiry, refresh races, revocation |
| P4-2 | If go: metadata adapter with `lyrics_sync_allowed = false` | Contract tests; 429/`Retry-After` and backoff with jitter tested |

## Phase 6: Release hardening (browser only)

Security review, performance validation in real browsers, provenance
attestations and signing, Release Please, store submission documentation,
release and operational runbooks.

## Documentation still to write (by phase)

| Document | Phase |
| --- | --- |
| Synchronization specification | 1 |
| Provider contracts | 1 |
| Release guide, store submission and source-reproducibility notes | 3 / 6 |
| Operational runbooks (incident response, key rotation, store takedown) | 6 |

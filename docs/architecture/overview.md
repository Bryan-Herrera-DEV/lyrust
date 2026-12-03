# Architecture overview

Status: **Proposed** (Phase 0). Decisions behind this document are recorded in
[ADR-0001](../adr/0001-rust-core-and-platform-harnesses.md),
[ADR-0002](../adr/0002-hexagonal-modular-architecture.md) and
[ADR-0004](../adr/0004-webassembly-browser-runtime.md).

Scope: **browser delivery only** (Chrome, Edge, Firefox; Manifest V3). Desktop
delivery is deferred by product-owner decision and is not designed here.

## 1. Shape of the system

Lyrust is a **modular monolith** organized as **ports and adapters**. A pure
Rust core holds the domain model and the synchronization engine. It compiles
to WebAssembly. TypeScript holds only presentation code and the browser's own
capabilities.

> **As built in v0.1.0** ([ADR-0004 update](../adr/0004-webassembly-browser-runtime.md)):
> the WASM engine runs in the **lyrics window page**, not in the background.
> The background is a thin TypeScript adapter (Spotify OAuth PKCE, polling,
> storage). It sends validated snapshots over the `lyrust/state/v1` port.
> There are no content scripts. The diagram below shows the original target;
> the in-page overlay is backlog item P3-12.

```mermaid
flowchart LR
  subgraph BG["Background (SW / event page) — TypeScript"]
    S["SpotifySession<br/>PKCE · single-flight refresh · adaptive polling"]
    ST[("storage.local / session")]
    S <--> ST
  end
  subgraph PAGE["Lyrics window (extension page)"]
    E["WASM LyricsEngine<br/>(lyrust-sync + lyrust-lyrics)"]
    UI["Svelte 5 view · rAF"]
    UI -- "activeLine(now)" --> E
  end
  POP["Popup / Options"]
  S -- "port: state (sampledAgoMs)" --> PAGE
  S -- "port: state" --> POP
  PAGE -- "requests (validated)" --> S
  API["api.spotify.com<br/>currently-playing"] -- "read-only" --> S
```

```mermaid
flowchart LR
  subgraph Browser["Browser (MV3 extension)"]
    direction LR
    subgraph BG["Background context (Chrome service worker / Firefox event page)"]
      WASM["lyrust-wasm<br/>(harness, WASM boundary)"]
      CORE["Rust core<br/>domain · sync · lyrics · application"]
      WASM --> CORE
      BGA["TS platform adapters<br/>storage · alarms · identity · fetch"]
      WASM <-->|ports via JS imports| BGA
    end
    CS["Content script<br/>overlay host (Shadow DOM)"]
    POP["Popup / options<br/>Svelte 5 UI"]
    CS <-->|versioned protocol| BG
    POP <-->|versioned protocol| BG
  end
  LRC[("User-supplied<br/>LRC files")] --> BGA
  MOCK["Mock playback provider<br/>(deterministic)"] --> CORE
  SP["Spotify Web API<br/>(Phase 4, gated)"] -.->|metadata only, if authorized| BGA
```

Key properties:

- **One source of truth for timing.** Synchronization runs only in Rust. The
  UI renders snapshots it receives and never re-implements timing logic.
- **Recoverable background.** Chrome may stop the service worker after 30 s
  idle; Firefox uses a non-persistent event page. Durable state lives in
  `storage.local` / IndexedDB, never in globals ([ADR-0003](../adr/0003-local-first-storage-and-processing.md)).
- **Narrow, versioned boundaries.** Every message crossing content script,
  popup, background and WASM is validated and versioned, with request IDs and
  typed errors.
- **Least privilege.** Content scripts never see credentials. Host permissions
  are requested narrowly ([threat model](../security/threat-model.md)).

## 2. Layers

| Layer | Responsibility | May depend on | Examples (target) |
| --- | --- | --- | --- |
| Domain | Entities, value objects, invariants, pure algorithms | Domain only | `lyrust-domain`, `lyrust-sync`, `lyrust-lyrics` |
| Ports | Traits describing external capabilities | Domain | `lyrust-ports` |
| Application | Use cases orchestrating domain through ports | Domain, Ports | `lyrust-application` |
| Adapter | Port implementations, provider DTO mapping, protocol DTOs | Domain, Ports | `providers/*`, `adapters/*`, `lyrust-protocol` |
| Harness | Composition roots and platform boundaries | Everything above | `lyrust-wasm` |
| Tooling | Repository automation, never shipped | Nothing in the product | `xtask` |

The machine-checked version of this table is
[dependency-rules.md](dependency-rules.md), enforced by `cargo xtask arch`
(part of `just lint`).

## 3. Crate map

Only crates with code exist. The rest of the map shows the target layout;
each crate is created when its responsibility and boundary justify it
(AGENTS.md, "Adding a crate").

```mermaid
flowchart TD
  domain["lyrust-domain ✅ Phase 0 seed"]
  sync["lyrust-sync (Phase 1)"]
  lyrics["lyrust-lyrics (Phase 1, LRC parser)"]
  ports["lyrust-ports (Phase 1)"]
  app["lyrust-application (Phase 1)"]
  mock["providers/mock-playback (Phase 1)"]
  local["providers/local-lyrics (Phase 1)"]
  protocol["lyrust-protocol (Phase 2)"]
  wasm["lyrust-wasm (Phase 2)"]
  xtask["xtask ✅ tooling"]

  sync --> domain
  lyrics --> domain
  ports --> domain
  app --> ports
  app --> domain
  mock --> ports
  local --> ports
  protocol --> domain
  wasm --> app
  wasm --> mock
  wasm --> local
  wasm --> protocol
```

Phase 1 may merge `lyrust-sync` and `lyrust-lyrics` into `lyrust-domain`
modules if separate crates add no boundary value; that is a deliberate
open question ([backlog](../roadmap/backlog.md)).

JavaScript workspace (pnpm), created in Phases 2–3:

| Package | Purpose |
| --- | --- |
| `apps/browser-extension` | WXT project; Chrome/Edge (service worker) and Firefox (event page) builds |
| `apps/playground` | Vite + Svelte page that drives the WASM core with the mock provider |
| `packages/ui` | Svelte 5 overlay components |
| `packages/design-tokens` | Colors, typography, motion tokens (dark-first, graphite + rust orange) |
| `packages/contracts` | TypeScript types generated from or verified against `lyrust-protocol` |
| `packages/wasm-loader` | Lazy, idempotent WASM initialization for MV3 contexts |

## 4. Runtime flows (target)

### Track change with stale-result protection

```mermaid
sequenceDiagram
  participant P as PlaybackProvider (adapter)
  participant A as Application (Rust)
  participant L as LyricsProvider (adapter)
  participant UI as Overlay
  P->>A: snapshot(track B, position, generation 7)
  A->>A: cancel lookup for generation 6
  A->>L: find lyrics(track B) [generation 7]
  L-->>A: result for generation 6 (late)
  A->>A: discard: generation mismatch
  L-->>A: lyrics document [generation 7]
  A->>UI: view state (current/prev/next line)
  loop each animation frame (UI cadence)
    UI->>A: tick(monotonic now)
    A-->>UI: active line index (binary search, no allocation)
  end
```

Provider refresh cadence (seconds) is independent of the render cadence
(animation frames). Rendering never triggers network requests.

## 5. Cross-cutting concerns

| Concern | Approach | Where |
| --- | --- | --- |
| Errors | Typed `thiserror` enums per layer; stable error codes at the protocol boundary | Rust crates, `lyrust-protocol` |
| Diagnostics | `tracing` in Rust; sanitized, no tokens or lyrics; local export with consent | ADR-0010, threat model |
| Time | Explicit unit types; injectable monotonic clock | ADR-0008 |
| Persistence | Versioned schemas with migration tests | ADR-0003 |
| Security | Least privilege, CSP `'wasm-unsafe-eval'` only, no remote code | ADR-0010 |
| Compliance | Provider capabilities gate features; Spotify sync disabled | ADR-0009, [spotify.md](../compliance/spotify.md) |

## 6. Trade-offs considered

- **WASM in background vs. in content scripts.** Background keeps the `.wasm`
  out of `web_accessible_resources` (pages could fingerprint it) and keeps one
  engine instance per browser. Cost: one message hop per state change. Ticks
  are cheap and can be batched, so this is acceptable (ADR-0004).
- **Rust vs. TypeScript for synchronization.** Rust gives one deterministic
  implementation that native and WASM builds share, with property tests and
  fuzzing. Cost: a WASM boundary and a heavier toolchain (ADR-0001).
- **Modular monolith vs. many crates.** Crates are created only for real
  boundaries. Too many crates slow builds and add ceremony; too few let
  dependencies leak. Rules are checked in CI so the boundary survives either
  way (ADR-0002).

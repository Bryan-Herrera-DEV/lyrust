# ADR-0004: WebAssembly Browser Runtime

- Status: Proposed
- Date: 2026-12-03
- Deciders: Lyrust maintainers (pending review)

## Context

The Rust core (ADR-0001) must run in Chrome, Edge and Firefox MV3 extensions.
Facts that constrain where and how WASM runs:

- **CSP**: `'wasm-unsafe-eval'` must be declared in
  `content_security_policy.extension_pages`. It is supported from Chrome 103
  and Firefox 102. The most permissive extension-page CSP Chrome allows is
  `script-src 'self' 'wasm-unsafe-eval'; object-src 'self';`.
- **Chrome background**: an MV3 service worker. Module workers support static
  `import` but **not dynamic `import()`**. The worker is terminated after 30 s
  idle, and each event is limited to 5 minutes.
- **Firefox background**: MV3 has no background service worker. Firefox uses
  an event page (`background.scripts`), which WXT emits for Firefox MV3.
- **Content scripts**: running WASM there means fetching the `.wasm` file,
  which must then be listed in `web_accessible_resources`. That exposes it to
  every page. In Firefox, most DOM APIs follow the page's CSP; whether WASM
  works on CSP-strict sites is unverified.
- No remote code: all JS and WASM must be packaged locally.

## Decision drivers

- Minimal CSP relaxation and no exposure of extension resources to pages.
- Survive background termination: the background must be able to restart at
  any time.
- Small binary (budget: below 500 KB compressed) and cheap boundary calls.
- Identical behaviour on Chrome and Firefox.

## Considered options

1. **WASM only in extension contexts (background plus extension pages);
   content scripts are thin renderers fed by messages (chosen).**
   - Pros: no `web_accessible_resources` exposure; the page CSP is
     irrelevant; a single instance owns the sync state; the CSP change is
     limited to `extension_pages`.
   - Cons: a message hop for every state update to the overlay; the render
     loop in the content script must interpolate between updates.
2. **WASM in each content script.**
   - Pros: no messaging latency; per-tab isolation.
   - Cons: the WASM must be web-accessible (fingerprintable by pages); risk
     of page-CSP interference in Firefox; N instances and duplicated state.
3. **Offscreen document hosting WASM** (Chrome).
   - Pros: a DOM-capable long-lived context in Chrome.
   - Cons: `offscreen` does not exist in Firefox, so the two browsers would
     diverge.

## Decision

Adopt option 1.

- The WASM module loads in the background context (Chrome service worker or
  Firefox event page) and in extension pages (popup, options, and the Phase 2
  playground) when they need it.
- Background initialization: **register every event listener synchronously at
  top level**. Initialize WASM lazily on first need through a memoized promise
  that handlers await. Use static imports of the wasm-bindgen output; never
  dynamic `import()`. Whether top-level `await` works in a service worker
  module is unverified, so do not rely on it.
- Durable and recoverable state lives in storage (ADR-0003), never only in
  WASM memory, because the worker may die at any time.
- **Narrow boundary**: few coarse-grained calls, versioned serialized contracts
  (defined in Phase 2 in `lyrust-protocol`), and no per-frame calls across
  the boundary. The content script receives snapshots plus timing data and
  interpolates locally for rendering. The sync rules themselves stay in Rust
  (ADR-0008).
- Build: `wasm32-unknown-unknown` plus wasm-bindgen (0.2.130 current, with the
  CLI version pinned to the crate version), output packaged locally by WXT.
  Size optimization (`wasm-opt`, `opt-level`) happens only after measurement.
- CSP: add only `'wasm-unsafe-eval'` to `extension_pages`. Never add
  `unsafe-eval` and never use remote sources.

## Consequences

### Positive

- The smallest CSP and permission footprint; nothing exposed to web pages.
- One authoritative engine instance per browser profile.
- The same architecture works on both browsers.

### Negative

- Message latency between background and content script. The overlay needs
  local interpolation to stay smooth, which is presentation-only.
- Lazy initialization adds first-event latency after each worker wake-up.

### Risks and mitigations

- *wasm-bindgen CLI and crate version mismatch*: pin both and check in
  `just doctor` (Phase 2).
- *Worker killed mid-operation*: idempotent handlers, generation IDs
  (ADR-0008), and persisted session state.
- *Bundle size creep*: measure the size in CI against the budget (Phase 2).

## Compliance and verification

- Phase 2: `wasm-bindgen-test` and native-versus-WASM consistency tests;
  bundle size check.
- Phase 3: browser lifecycle tests (worker termination and restart) on
  real Chrome and Firefox.

## Revisit triggers

- Measured message latency prevents 100 ms sync accuracy.
- Firefox ships MV3 background service workers.
- A content-script WASM need appears that the background cannot serve.

## References

- [Technology assessment](../engineering/technology-assessment.md)
- [Threat model](../security/threat-model.md)
- ADR-0001, ADR-0003, ADR-0005, ADR-0008

## Decision update 2026-12-03: WASM runs in the rendering pages

v0.1.0 refines where the core runs:

- The **lyrics window** (an extension page) instantiates the WASM engine and
  renders from it with `requestAnimationFrame`. Each rendering surface owns
  one engine instance.
- The **background** stays a thin TypeScript adapter: Spotify OAuth, polling,
  storage and fan-out of validated playback snapshots over a versioned port
  (`lyrust/state/v1`). It does not load WASM, which avoids module-worker and
  dynamic-import constraints in the Chrome service worker.
- Snapshots carry `sampledAgoMs`. Each page maps it onto its own
  `performance.now()` clock, so engines in different contexts estimate the
  same position.
- **No content scripts** in v0.1.0. The overlay is an extension window, plus
  Document Picture-in-Picture on Chromium for always-on-top. An in-page
  overlay (Shadow DOM) is future work; it would need its own engine
  instance and an ADR for the extra host permissions.

Synchronization logic is still only in Rust. TypeScript forwards snapshots
and renders indices (verified by `e2e/sync.spec.ts`).

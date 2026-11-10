# ADR-0005: WXT Browser Extension Toolchain

- Status: Proposed
- Date: 2026-12-03
- Deciders: Lyrust maintainers (pending review)

## Context

Lyrust targets Chrome, Edge and Firefox with Manifest V3 from one codebase.
Browser differences we must handle:

- Chrome has an MV3 background service worker. Firefox has an event page
  (`background.scripts`).
- Firefox requires `browser_specific_settings.gecko.id`. For new AMO
  submissions since 2025-11-03 it also requires
  `browser_specific_settings.gecko.data_collection_permissions`, supported
  from Firefox 140.
- Since Chrome 148, every API is also available under the `browser`
  namespace.
- AMO requires a reproducible sources archive. Its reviewers build on
  Ubuntu 24.04 ARM64 with Node 24.14.0.

Current versions (2026-12-03): `wxt` 0.21.5, which is pre-1.0, needs Node ≥ 22
and accepts Vite ^6.3.4 to ^8. `@wxt-dev/module-svelte` is 2.0.5, with
`@sveltejs/vite-plugin-svelte` 7.3.3 requiring Vite ^8. Svelte is 5.60.1,
Tailwind CSS 4.3.5, and Vite 8.4.1. TypeScript 7.0.2 is the current release,
but svelte-check compatibility with it is unverified; TypeScript 6.0.3 is the
fallback. pnpm 11.29.0 is pinned (pnpm 12 is a rewrite and is deferred), on
Node 24.23.0 LTS.

## Decision drivers

- One codebase that emits a correct manifest per browser.
- Firefox MV3 support, including AMO source packaging.
- Development speed (HMR, auto-reload) without sacrificing security.
- A mature ecosystem that will be maintained over time.

## Considered options

1. **WXT with the Svelte module (chosen).**
   - Pros: per-browser manifests (`--mv3` or `manifestVersion: 3` for
     Firefox); `wxt zip` produces both the extension zip and the Firefox
     sources zip; Vite-based; active maintenance.
   - Cons: pre-1.0, so breaking changes are possible (0.21 removed `url:`
     imports and changed zip include/exclude semantics); it forces Vite 8.
2. **Plasmo.**
   - Pros: popular and opinionated.
   - Cons: React-centric; weaker fit for Svelte 5; less control over the
     manifest per browser.
3. **Hand-rolled Vite plus manifests.**
   - Pros: full control and no framework risk.
   - Cons: we would reimplement manifest generation, HMR for extensions, zip
     packaging and Firefox source archives, which is a maintenance burden.
4. **CRXJS Vite plugin.**
   - Pros: lightweight.
   - Cons: Chrome-first; Firefox MV3 support and source zips would have to be
     solved separately.

## Decision

Adopt WXT for `apps/browser-extension` (Phase 3) with:

- **Exact version pins** for `wxt`, `@wxt-dev/module-svelte`, Svelte, Vite,
  Tailwind and TypeScript (`savePrefix: ""`, Renovate updates, and a 7-day
  release cooldown). WXT minor upgrades are reviewed against its upgrade
  guide.
- **MV3 on every target**, Firefox included (WXT defaults Firefox to MV2, so
  `manifestVersion: 3` is mandatory).
- **Firefox manifest**: a permanent `gecko.id` (email-like, at most 80
  characters), `data_collection_permissions.required: ["none"]` while that
  stays true (ADR-0003), and a Firefox minimum of 140.
- **Shared code with platform adapters**: a small adapter module isolates API
  differences (the background lifecycle, `browser` versus `chrome` where
  needed). Feature detection, not user-agent sniffing.
- **UI**: Svelte 5 plus Tailwind CSS 4 via `@tailwindcss/vite`. Overlay
  styles are isolated from host pages (shadow root, Phase 3). Tailwind
  behaviour inside shadow roots (rem sizing, `@property`) is unverified and
  must be tested.
- **TypeScript**: strict settings come from `tsconfig.base.json` (already
  validated with TS 6.0.3 and 7.0.2). The final TS major is chosen in Phase 2
  after checking svelte-check and WXT type generation.
- **Node 24 LTS** to match AMO reviewers. A move to Node 26 requires updating
  this ADR.

## Consequences

### Positive

- Chrome, Edge and Firefox artifacts come from one build pipeline.
- AMO source submission is supported by the tool.
- A familiar Vite developer experience.

### Negative

- Pre-1.0 churn may require migrations. The Vite 8 requirement constrains
  plugin choices.
- Our output depends on WXT's manifest generation; we must inspect the
  generated manifests in CI (Phase 3).

### Risks and mitigations

- *WXT abandonment or breaking change*: the extension shell stays thin (most
  logic lives in Rust and plain TS adapters), so migrating to hand-rolled Vite
  stays feasible.
- *Non-reproducible AMO builds* (the Rust-to-WASM toolchain on ARM64): pin the
  toolchain, document the build in the sources README, and verify
  reproducibility (backlog). Deterministic WASM output across architectures
  is unverified.

## Compliance and verification

- Phase 3: manifest snapshot tests per browser; `web-ext lint`; lifecycle tests
  on real browsers; checks of the `wxt zip` contents.

## Revisit triggers

- WXT 1.0 is released or maintenance stalls (no release in 6 months).
- svelte-check or WXT is incompatible with the chosen TypeScript major.
- Firefox ships MV3 background service workers.

## References

- [Technology assessment](../engineering/technology-assessment.md)
- [Development guide](../engineering/development.md)
- ADR-0004, ADR-0012

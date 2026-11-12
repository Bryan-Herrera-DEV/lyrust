# Technology compatibility assessment

Status: Phase 0, verified on **2026-12-03** against crates.io, the npm
registry, GitHub releases (`gh api`, `git ls-remote`) and official
documentation. Re-verify before adopting a component in its phase.

Legend: ✅ adopted and verified locally · 🟡 selected, adopted in a later phase ·
⚠️ risk or open question · ⏸ deferred.

## 1. Rust toolchain and crates

| Component | Version | Status | Notes |
| --- | --- | --- | --- |
| Rust stable | 1.100.1 (2026-11-25) | ✅ | Pinned in `rust-toolchain.toml` with rustfmt, clippy, llvm-tools-preview and the wasm32 target |
| Edition | 2024, resolver 3 | ✅ | Needs Rust ≥ 1.85 |
| `wasm32-unknown-unknown` | built in | ✅ | `lyrust-domain` builds and passes Clippy for wasm32 (release) |
| thiserror | 2.0.21 | ✅ | Only external dependency of the domain crate |
| proptest | 1.12.0 | ✅ | Property tests (dev-only) |
| serde / serde_json | 1.0.229 / 1.0.154 | ✅ | Used by `xtask` only; protocol DTOs in Phase 2 |
| wasm-bindgen / -futures / -test | 0.2.130 / 0.4.80 / 0.3.80 | 🟡 Phase 2 | The bindgen CLI must match the crate version exactly; pin both |
| tracing | 0.1.44 | 🟡 Phase 1–2 | Allowed in application/adapters; not in the domain |
| criterion | 0.8.2 | 🟡 Phase 1 | Benchmarks for the sync engine |
| cargo-fuzz | 0.13.2 | 🟡 Phase 1 | Needs nightly and libFuzzer; Linux/macOS CI only |
| tokio, reqwest | — | ⏸ | Native-only; no native harness while desktop is deferred |

## 2. Rust developer tools

| Tool | Version | Status | Install source in CI |
| --- | --- | --- | --- |
| just | 1.59.0 | ✅ | `taiki-e/install-action` (prebuilt, `fallback: none`) |
| cargo-nextest | 0.9.152 | ✅ | same |
| cargo-llvm-cov | 0.9.2 | ✅ | same |
| cargo-deny | 0.22.1 | ✅ | same |
| cargo-audit | 0.23.0 | ✅ | same |
| zizmor | 1.33.1 | ✅ | same |
| gitleaks | 8.30.1 | ✅ (CI) | Release archive, SHA-256 verified; not installed locally |
| Trivy | v0.76.2 | ✅ (CI) | `trivy-action` v0.36.0, SHA-pinned after GHSA-69fq-xp46-6x23 |

Versions were chosen to be at least 7 days old on the verification date,
matching the cooldown policy.

## 3. JavaScript platform

| Component | Version | Status | Notes |
| --- | --- | --- | --- |
| Node.js | 24.23.0 (LTS "Krypton") | ✅ | Node 26 is the newest LTS line, but **AMO reviewers rebuild sources with Node 24** (24.14.0, Ubuntu 24.04 ARM64), so 24 keeps builds reproducible for review. Local 24.16.0 works (`engines: >=24.11.0`) |
| pnpm | 11.29.0 | ✅ | pnpm switches itself to the pinned version (`pmOnFail: download`). pnpm 12 is current but a rewrite; adopting it needs an ADR (Renovate is capped at `<12`) |
| TypeScript | 7.0.2 latest; 6.0.3 | 🟡 Phase 2 / ⚠️ | `tsconfig.base.json` compiles cleanly under both. TypeScript 7 is the native compiler; `svelte-check` and other tools that use the TypeScript JS API may need 6.x. Decide in Phase 2 |
| WXT | 0.21.5 | 🟡 Phase 3 / ⚠️ | Pre-1.0 (pin exact versions). Needs Node ≥ 22 and Vite 8 through the Svelte module. Builds MV2 for Firefox by default, so MV3 needs `manifestVersion: 3`. `wxt zip` produces the AMO sources zip |
| @wxt-dev/module-svelte | 2.0.5 | 🟡 Phase 3 | Peer dependencies `svelte >=5`, `wxt >=0.18.6` |
| Svelte | 5.60.1 | 🟡 Phase 2 | Runes; with Tailwind, avoid `<style>` blocks or use `@reference` |
| Vite | 8.4.1 | 🟡 Phase 2 | Required by `@sveltejs/vite-plugin-svelte` 7.x |
| Tailwind CSS | 4.3.5 (+ `@tailwindcss/vite`) | 🟡 Phase 2 / ⚠️ | Browser baseline Chrome 111, Firefox 128. Rem units and `@property` behavior inside Shadow DOM need verification |
| Vitest | 5.1.2 | 🟡 Phase 2 | |
| Playwright | 1.65.2 | 🟡 Phase 3 | Chromium extensions in persistent contexts; Firefox extension testing needs `web-ext` |

## 4. Browser platform constraints

| Constraint | Chrome / Edge | Firefox | Design response |
| --- | --- | --- | --- |
| Background | Service worker (30 s idle, 5 min per event, no dynamic `import()`) | Event page (`background.scripts`); no MV3 service worker support | Stateless background; register listeners synchronously; lazy WASM init (ADR-0004) |
| WASM CSP | `'wasm-unsafe-eval'` since Chrome 103 | since Firefox 102 | `script-src 'self' 'wasm-unsafe-eval'` only |
| Manifest identity | Store-assigned ID | `browser_specific_settings.gecko.id` required; `data_collection_permissions` required for new AMO submissions (Firefox 140+) | Treat the gecko ID as permanent; declare `"none"` data collection unless that changes |
| Session storage | `storage.session` 10 MB, in memory | supported | Volatile caches only; durable state in `storage.local` |
| Namespace | `browser.*` from Chrome 148 | `browser.*` | Use WXT's `browser` abstraction |

Proposed minimum versions (to decide in Phase 3): Chrome/Edge ≥ 111 (the
Tailwind baseline) or ≥ 148 (native `browser` namespace); Firefox ≥ 140 (data
consent) on the ESR channel.

## 5. Reproducible environments

| Environment | Status | Verification |
| --- | --- | --- |
| Local Windows 11 (this machine) | ✅ | `just check`, `just coverage`, `just audit-deps`, `just audit-workflows`, `just doctor` all ran |
| GitHub Actions (ubuntu-24.04, windows-2025, macos-15) | ⚠️ not executed | The repository has no remote yet; workflows were checked statically with zizmor |
| Dev Container (`.devcontainer/`) | ⚠️ not built | Docker daemon not running. Base image pinned by digest; Node.js and rustup verified by SHA-256 |
| Nix flake (`flake.nix`) | ⚠️ not evaluated | Nix unavailable on Windows; `flake.lock` not generated yet |

## 6. Out of scope (deferred by product decision)

Tauri v2, the desktop overlay, native credential stores and `lyrust-native`
are deferred. The core stays free of platform dependencies, so a future
native harness can reuse it ([ADR-0001](../adr/0001-rust-core-and-platform-harnesses.md)).

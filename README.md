# Lyrust

**Lyrics beyond the player.** A customizable, synchronized lyrics overlay for
the browser, built on a deterministic Rust core compiled to WebAssembly.

> **Status: v0.1.0 (development builds).** Working extensions for Chrome,
> Edge and Firefox. They connect to Spotify (OAuth PKCE, read-only) and sync
> lyrics files you load to what you are playing, in a lyrics window that can
> float on top on Chromium. Not yet published to any store; see the
> [release guide](docs/engineering/release.md) and the
> [roadmap](docs/roadmap/backlog.md).

## Goals

- Lyrics in a configurable overlay that is independent of the music player's UI.
- One deterministic synchronization engine written in Rust, running as WASM
  in Chrome, Edge and Firefox (Manifest V3).
- Local-first: no backend, no telemetry, no listening history.
- Only authorized integrations. The Spotify integration relies on the
  authorization reported by the product owner; the written reference is
  pending ([assessment](docs/compliance/spotify.md)).

Desktop applications are out of scope for now.

## Quick start

Prerequisites: [rustup](https://rustup.rs), Node.js 24 LTS, pnpm and
[just](https://github.com/casey/just) (`cargo install --locked just@1.59.0`).

```sh
just bootstrap   # pinned toolchain, tools and JS dependencies
just doctor      # verify the environment
just check       # Rust gates + extension typecheck and unit tests
just zip-ext     # store-ready zips in apps/browser-extension/.output/
```

To try it, load `apps/browser-extension/.output/chrome-mv3` (or
`firefox-mv3`) as an unpacked extension and follow
[Connect Spotify](docs/engineering/release.md#3-connect-spotify).

You can also use the Dev Container (`.devcontainer/`) or `nix develop`. See
the [development guide](docs/engineering/development.md).

## Repository map

| Path | Contents |
| --- | --- |
| `crates/lyrust-domain`, `lyrust-lyrics`, `lyrust-sync` | Pure Rust core: domain model, LRC parser, deterministic sync engine |
| `crates/lyrust-wasm` | WebAssembly boundary (`wasm-bindgen`) |
| `apps/browser-extension` | WXT + Svelte 5 + Tailwind extension (Chrome, Edge, Firefox) |
| `packages/lyrust-wasm` | Generated JS bindings consumed by the extension |
| `xtask` | Architecture rule checks and environment diagnostics |
| `docs/` | [Documentation index](docs/README.md): architecture, ADRs, security, compliance, roadmap |
| `.github/` | CI, security and CodeQL workflows; Renovate configuration |

## Contributing and security

- [CONTRIBUTING.md](CONTRIBUTING.md): workflow, commits, reviews.
- [AGENTS.md](AGENTS.md): rules for AI agents and contributors.
- [SECURITY.md](SECURITY.md): private vulnerability reporting.

## License

No license has been chosen yet; until one is, all rights are reserved.
Choosing one is backlog item P0-L1.

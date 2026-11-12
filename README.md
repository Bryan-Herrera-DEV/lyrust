# Lyrust

**Lyrics beyond the player.** A customizable, synchronized lyrics overlay for
the browser, built on a deterministic Rust core compiled to WebAssembly.

> **Status: Phase 0 (engineering foundation).** There is no usable extension
> yet. This repository contains the toolchain, quality and security gates,
> architecture and decision records, and a small domain seed. See the
> [roadmap](docs/roadmap/backlog.md).

## Goals

- Lyrics in a configurable overlay that is independent of the music player's UI.
- One deterministic synchronization engine written in Rust, running as WASM
  in Chrome, Edge and Firefox (Manifest V3).
- Local-first: no backend, no telemetry, no listening history.
- Only authorized integrations. Spotify's rules currently prohibit
  synchronizing its playback with lyrics, so live Spotify lyrics sync is
  disabled ([assessment](docs/compliance/spotify.md)).

Desktop applications are out of scope for now.

## Quick start

Prerequisites: [rustup](https://rustup.rs), Node.js 24 LTS, pnpm and
[just](https://github.com/casey/just) (`cargo install --locked just@1.59.0`).

```sh
just bootstrap   # pinned toolchain, tools and JS dependencies
just doctor      # verify the environment
just check       # format, lint, architecture rules, tests, wasm32 build, docs
```

You can also use the Dev Container (`.devcontainer/`) or `nix develop`. See
the [development guide](docs/engineering/development.md).

## Repository map

| Path | Contents |
| --- | --- |
| `crates/lyrust-domain` | Pure domain model (Phase 0 seed: validated identifiers) |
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

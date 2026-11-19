# Architecture dependency rules

These rules are **enforced** by `cargo xtask arch` (run by `just lint` and in
CI). The implementation is `xtask/src/arch.rs`; keep this document and the
`RULES` table in that file in sync.

## Layer rules

A crate may have a normal or build dependency on a workspace crate only when
the edge is allowed below. Dev-dependencies (tests, benchmarks) are exempt.

| From \ To | Domain | Ports | Application | Adapter | Harness | Tooling |
| --- | :-: | :-: | :-: | :-: | :-: | :-: |
| **Domain** | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ |
| **Ports** | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ |
| **Application** | ✅ | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Adapter** | ✅ | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Harness** | ✅ | ✅ | ✅ | ✅ | ❌ | ❌ |
| **Tooling** | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |

Notes:

- Adapters do not depend on the application layer or on each other. They
  implement ports; the harness wires them together.
- Tooling (`xtask`) is fully separate from product code.

## External dependency allowlists

Crates in **pure layers** (Domain, Ports, Application) must declare an
explicit allowlist of external crates. Anything not listed fails the check.
This keeps browser APIs (`wasm-bindgen`, `js-sys`, `web-sys`), runtimes
(`tokio`), HTTP clients (`reqwest`), storage and provider SDKs out of the
core without maintaining a deny list.

Current rules:

| Crate | Layer | Allowed external crates | Workspace dependencies |
| --- | --- | --- | --- |
| `lyrust-domain` | Domain | `thiserror` | — |
| `lyrust-lyrics` | Domain | `thiserror` | `lyrust-domain` |
| `lyrust-sync` | Domain | `thiserror` | `lyrust-domain` |
| `lyrust-wasm` | Harness | any (currently `wasm-bindgen` only) | `lyrust-domain`, `lyrust-lyrics`, `lyrust-sync` |
| `xtask` | Tooling | any | — |

`lyrust-wasm` is the only crate allowed to depend on `wasm-bindgen`. The
pure crates' allowlists keep `wasm-bindgen`, `js-sys` and `web-sys` out of
them. Even with generated `wasm-bindgen` glue, the harness builds under the
workspace-wide `unsafe_code = "forbid"`. Verified on 2026-12-03 with Clippy
for native and `wasm32-unknown-unknown`.

## What the check reports

- A workspace crate with no rule (new crates must choose a layer explicitly).
- A rule for a crate that no longer exists.
- A forbidden workspace edge, for example `application → adapter`.
- An external dependency outside a pure crate's allowlist, including build
  dependencies.

## Checks beyond the tool

These rules are not machine-checked yet and are enforced in code review:

- Domain types do not derive serialization traits for external formats.
  Provider and protocol DTOs live in adapters and map explicitly to domain
  types.
- Port traits do not require `Send`/`Sync` unless every implementation needs
  it: browser implementations are single-threaded (ADR-0007).
- No `unsafe` anywhere (`unsafe_code = "forbid"` at the workspace level).
  An exception requires an ADR and a `// SAFETY:` comment.

## Changing the rules

1. Explain the change in an ADR (or amend ADR-0002) and update this file.
2. Update `RULES` in `xtask/src/arch.rs` and its tests.
3. `just lint` must pass.

Verified on 2026-12-03 by injecting `serde_json` into `lyrust-domain`: the
check failed with `external dependency serde_json is not in the allowlist for
this domain crate` and passed again after the change was reverted.

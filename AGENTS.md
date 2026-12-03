# AGENTS.md — operating guide for AI agents and contributors

Lyrust is a long-lived product, not a demo. Read this file before changing
anything. When this file and other documents conflict, this file and the
accepted ADRs win; flag the conflict in your PR.

## 1. Project in one paragraph

Lyrust ("Lyrics beyond the player") is a browser extension (Chrome, Edge,
Firefox; MV3) that shows a customizable lyrics overlay kept in sync with an
authorized playback source. A pure Rust core (domain and synchronization)
compiles to WebAssembly and runs in the extension's background context.
TypeScript and Svelte 5 handle presentation only. **Desktop is out of scope**:
do not add Tauri, native harnesses or desktop code.

## 2. Read first

| Topic | Document |
| --- | --- |
| Architecture and layers | [docs/architecture/overview.md](docs/architecture/overview.md) |
| Enforced dependency rules | [docs/architecture/dependency-rules.md](docs/architecture/dependency-rules.md) |
| Decisions | [docs/adr/](docs/adr/README.md) |
| What to build next | [docs/roadmap/backlog.md](docs/roadmap/backlog.md) |
| Quality gates | [docs/engineering/quality-gates.md](docs/engineering/quality-gates.md) |
| Spotify rules | [docs/compliance/spotify.md](docs/compliance/spotify.md) |
| Threats | [docs/security/threat-model.md](docs/security/threat-model.md) |

## 3. Commands

Always use the justfile; never invent ad-hoc equivalents in CI or docs.

```sh
just doctor     # environment report
just check      # fmt-check + lint (clippy native/wasm32 + arch rules) + test + check-wasm + docs
just coverage   # ≥ 90 % line coverage on critical crates
just security   # cargo-deny, cargo-audit, zizmor, gitleaks
```

Extension: `just build-ext`, `just zip-ext`, `just lint-firefox`,
`just test-e2e`, `just dev-chrome`, `just dev-firefox`
([release guide](docs/engineering/release.md)).

A change is not done until `just check` passes; it covers Rust and the
extension's typecheck and unit tests. Run `just coverage` when you touch
critical crates, `just test-e2e` when you touch the extension, and
`just security` when you change dependencies or workflows.

## 4. Hard rules

1. **Spotify stays inside the ADR-0009 boundaries.** Synchronization of
   user-supplied lyrics to Spotify playback is enabled on the product owner's
   statement of authorization (written reference pending, see
   docs/compliance/spotify.md §0). Keep the read-only scope, take lyrics only
   from user files, persist no Spotify content, and never add playback
   control. Never reverse-engineer private endpoints, use session cookies,
   extract internal tokens, read or modify the Spotify web player DOM, or
   intercept audio.
2. **Domain purity.** `lyrust-domain` (and future Ports and Application crates)
   must not depend on browser APIs, `wasm-bindgen`, runtimes, HTTP, storage
   or provider code. `cargo xtask arch` enforces this. Do not weaken it to
   make a build pass.
3. **No panics in production paths.** `unwrap`, `expect`, `panic!`, `todo!`
   and `unimplemented!` are denied outside tests. Return typed errors.
4. **No `unsafe`** (`forbid`). An exception needs an ADR.
5. **Explicit time units.** Never use bare `u64`/`f64` for positions,
   durations or offsets in domain APIs.
6. **No secrets in code, logs or errors.** Errors must not echo user values
   (see `IdentifierError`). Never log tokens, lyrics text or listening data.
7. **No remote code** in the extension. CSP stays `'self' 'wasm-unsafe-eval'`.
8. **Do not disable, skip or weaken** tests, lints, security checks or
   coverage thresholds to get green CI. Fix the cause or ask.
9. **Do not fabricate results.** Report the commands you ran and their real
   output. Say what you did not run and why.
10. **Lyrics fixtures are original** or explicitly licensed. Never copy
    commercial lyrics into the repository.

## 5. Making changes

- Small, reviewable pull requests with Conventional Commits
  (`feat(domain): …`, `fix(sync): …`, `docs(adr): …`, `ci: …`, `chore(deps): …`).
- Before coding, state your assumptions, the security implications and the
  acceptance criteria (copy them from the backlog item).
- Public contracts (protocol messages, storage schemas, port traits) change
  only through versioning plus tests.
- Update the documentation in the same PR as the code.

### Adding a dependency

1. Check maintenance, license, advisories and target support
   (`wasm32-unknown-unknown` for core crates).
2. Use a version at least 7 days old; add it to `[workspace.dependencies]`.
3. For pure-layer crates, add it to the crate's allowlist in `xtask/src/arch.rs`
   **and** [dependency-rules.md](docs/architecture/dependency-rules.md), and
   justify it in the PR.
4. Run `just check` and `just audit-deps`. A new license must be added to
   `deny.toml` in a separately reviewed change.

### Adding a crate

Create one only when it has a distinct responsibility and dependency boundary.
Add it to `members` in `Cargo.toml`, give it `[lints] workspace = true`,
declare its layer in `xtask/src/arch.rs` and the rules document, and add it
to `wasm_crates` in the justfile if it ships to the browser.

### Adding a just recipe

Only for a capability that exists. A recipe must fail loudly when a
prerequisite is missing, never print fake success.

## 6. Code conventions

- Rust: edition 2024; `rustfmt` defaults (`rustfmt.toml`); Clippy pedantic.
  Every public item has rustdoc. Prefer validated constructors (`new` returning
  `Result`) and `#[non_exhaustive]` on public error enums.
- Tests: assert specific error variants and values; property tests use
  independent oracles; time-based tests use an injected clock.
- TypeScript 6.0.3 (svelte-check does not support 7.x yet). Extend
  `tsconfig.base.json` (strict, `noUncheckedIndexedAccess`,
  `exactOptionalPropertyTypes`, `erasableSyntaxOnly`). No sync logic in
  TypeScript: pages forward snapshots to the WASM engine and render indices.
- Extension boundaries: every message is validated (`src/lib/protocol.ts`);
  only the background touches credentials; no content scripts; text is never
  rendered as HTML (`{@html}` is forbidden).
- Documentation, identifiers, commit messages and ADRs are in English.

## 7. When to stop and ask

- The task needs a provider capability whose terms are unclear.
- A change would add a permission, a host permission or a CSP relaxation.
- A dependency needs an exception (license, advisory, unmaintained crate).
- A decision is irreversible or contradicts an ADR.

# Development guide

## 1. Prerequisites

| Tool | How to get it | Notes |
| --- | --- | --- |
| rustup | <https://rustup.rs> | The pinned toolchain installs from `rust-toolchain.toml` |
| Node.js 24 LTS | <https://nodejs.org> or a version manager reading `.node-version` | `engines: >=24.11.0` |
| pnpm | <https://pnpm.io/installation> (any 10.x/11.x) | Switches itself to the pinned 11.29.0 |
| just | `cargo install --locked just@1.59.0` or your package manager | Needed before `just bootstrap` |
| gitleaks (optional) | <https://github.com/gitleaks/gitleaks/releases> | Only for `just scan-secrets`; CI always runs it |
| C toolchain/linker | MSVC Build Tools (Windows), Xcode CLT (macOS), `build-essential` (Linux) | Needed by Rust |

Alternatives that provide everything: the **Dev Container**
(`.devcontainer/`, opened in VS Code or any Dev Containers client) or
**Nix** (`nix develop`). Both are unverified in Phase 0; see
[technology-assessment.md](technology-assessment.md#5-reproducible-environments).

## 2. First run

```sh
just bootstrap   # toolchain, pinned cargo tools, JS dependencies
just doctor      # environment report; fails if a required tool is missing
just check       # the same gates CI runs on every pull request
```

`just doctor` prints `[ ok ]`, `[warn]` (version drift, or an optional tool
missing) or `[FAIL]` (a required tool missing), and exits non-zero on any
`[FAIL]`.

## 3. Everyday commands

| Command | What it does |
| --- | --- |
| `just` | List recipes |
| `just fmt` / `just fmt-check` | Format / verify formatting |
| `just lint` | Clippy (native and wasm32, warnings are errors) and `cargo xtask arch` |
| `just test` | nextest (unit and property tests) and doctests |
| `just coverage` | Line coverage gate (≥ 90 %) on critical crates |
| `just docs` | rustdoc with warnings as errors |
| `just check-wasm` | Release build of the browser crates for `wasm32-unknown-unknown` |
| `just build` | Native build of every crate, plus `check-wasm` |
| `just security` | `audit-deps` (cargo-deny, cargo-audit), `audit-workflows` (zizmor), `scan-secrets` (gitleaks) |
| `just check` | `fmt-check`, `lint`, `test`, `check-wasm`, `docs` |

Extension recipes:

| Command | What it does |
| --- | --- |
| `just wasm` | Builds the Rust core for wasm32 and generates bindings into `packages/lyrust-wasm/pkg` (needs `wasm-bindgen-cli` 0.2.130) |
| `just dev-chrome` / `just dev-firefox` | Runs the extension with live reload |
| `just check-ext` | svelte-check and Vitest (part of `just check`) |
| `just build-ext` / `just zip-ext` | Production builds and store zips for Chrome, Edge and Firefox |
| `just lint-firefox` | Mozilla's add-on linter |
| `just test-e2e` | Playwright Chromium end-to-end tests |

Installing, connecting Spotify and releasing:
[release.md](release.md). Recipes that do not exist yet (`dev-playground`,
`test-wasm`) arrive with their capability. The justfile contains no
placeholder recipes.

## 4. Repository layout (Phase 0)

```text
.
├── crates/lyrust-domain/   Domain seed: validated identifiers (Phase 1 grows it)
├── xtask/                  Architecture rules (`cargo xtask arch`) and `doctor`
├── docs/                   Architecture, ADRs, security, compliance, roadmap
├── .github/                CI, security and CodeQL workflows, Renovate config
├── .devcontainer/          Dev Container (Dockerfile, pinned and verified)
├── flake.nix               Nix dev shell
├── justfile                Canonical commands and tool version pins
├── rust-toolchain.toml     Pinned Rust toolchain
├── deny.toml               cargo-deny policy
├── package.json            pnpm workspace root (no packages yet)
├── pnpm-workspace.yaml     Workspace globs and pnpm supply-chain settings
└── tsconfig.base.json      Strict TypeScript base config for future packages
```

## 5. Platform notes

- **Windows.** The justfile runs recipes with Windows PowerShell; each recipe
  line is a single command, so no shell-specific syntax is needed. pnpm may
  create a store at the drive root (for example `D:\.pnpm-store`) when the
  project is on a different drive from your user profile. This is pnpm's
  default for hard links; set `storeDir` in your global pnpm config to
  change it.
- **Line endings.** `.gitattributes` normalizes to LF. If git warns about
  CRLF conversion, your global `core.autocrlf` is overriding it; the repository
  attributes still win on commit.
- **Coverage** uses `llvm-tools-preview` from the pinned toolchain; no system
  LLVM is needed.

## 6. Updating pinned versions

| What | Where | Also update |
| --- | --- | --- |
| Rust toolchain | `rust-toolchain.toml` | `rust-version` in `Cargo.toml` if the minimum changes |
| Cargo tools | `justfile` (`*_pin`) | `.devcontainer/devcontainer.json` (only for `just`), `.github/actions/setup-rust/action.yml` (only for `just`) |
| Node.js | `.node-version` | `.devcontainer/Dockerfile` (version and both SHA-256 values) |
| pnpm | `package.json` `packageManager` | — |
| gitleaks | `.github/workflows/security.yml` | `GITLEAKS_SHA256` |
| Actions | `.github/**` | Renovate keeps SHA and version comment in sync |

Renovate proposes all of these (`.github/renovate.json5`) once the app is
installed on the repository.

## 7. Troubleshooting

| Symptom | Fix |
| --- | --- |
| `error: cannot update the lock file ... because --locked was passed` | You changed a manifest. Run `cargo update -w` (or a plain `cargo build`) and commit `Cargo.lock` |
| `just doctor` warns about Node.js drift | Use `.node-version` (24.23.0); minor drift is tolerated locally |
| `ERR_PNPM_IGNORED_BUILDS` | A dependency has an install script. Review it, then add it to `allowBuilds` in `pnpm-workspace.yaml` |
| `cargo xtask arch` fails after adding a crate | Add a rule in `xtask/src/arch.rs` and [dependency-rules.md](../architecture/dependency-rules.md) |

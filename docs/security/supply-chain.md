# Supply-chain policy

Status: **Implemented for Phase 0** (2026-12-03). Decisions are recorded in
[ADR-0011](../adr/0011-testing-and-quality-gates.md) and
[ADR-0012](../adr/0012-build-and-release-architecture.md).

## 1. Principles

1. **Pin everything** that executes in CI or developer environments: the Rust
   toolchain, cargo tools, Node.js, pnpm, actions (full commit SHA), container
   base images (digest) and downloaded binaries (SHA-256).
2. **Cool down new releases.** Nothing younger than 7 days is installed or
   proposed (Renovate `minimumReleaseAge`, pnpm `minimumReleaseAge: 10080`).
   Most malicious releases are detected and pulled within that window.
3. **Least privilege in CI.** Workflows default to `permissions: {}`; each job
   requests only what it needs.
4. **One source of truth per pin.** The justfile owns cargo tool versions;
   CI reads them with `just --evaluate ci_tools`.
5. **Verify downloads.** Tools come from `taiki-e/install-action` with
   `fallback: none` (checksum-verified prebuilt binaries, no source fallback)
   or from release archives checked against a pinned SHA-256.

## 2. Controls in place

| Control | Where | Enforced by |
| --- | --- | --- |
| Rust toolchain pin (1.100.1) | `rust-toolchain.toml` | rustup |
| Cargo lockfile, `--locked` everywhere | `Cargo.lock`, justfile | cargo |
| Advisories, yanked crates, unmaintained crates | `deny.toml` | `cargo deny check`, `cargo audit --deny warnings` |
| License allowlist (only licenses present today) | `deny.toml` | `cargo deny check licenses` |
| Registry and git source restrictions | `deny.toml` | `cargo deny check sources` |
| pnpm cooldown, trust policy, exotic subdependency block, reviewed build scripts, exact versions | `pnpm-workspace.yaml` | pnpm 11 |
| Actions pinned by SHA with version comments | `.github/` | zizmor `unpinned-uses`; Renovate keeps the digests current |
| Same-repository actions referenced with `$/` | workflows | zizmor `self-repository` |
| Workflow static analysis | `.github/workflows` | zizmor (regular and pedantic: 0 findings on 2026-12-03) |
| Secret scanning of full history | CI | gitleaks 8.30.1 (SHA-256 verified) |
| Filesystem vulnerability and misconfiguration scan | CI | Trivy v0.76.2 via `trivy-action` v0.36.0 (SHA-pinned) |
| CodeQL (GitHub Actions language) | CI | `codeql-action` v4.39.5 |
| Dependency updates | `.github/renovate.json5` | Renovate app (must be installed) |

## 3. Incident note: Trivy (GHSA-69fq-xp46-6x23)

On 2026-03-19, tags 0.0.1–0.34.2 of `aquasecurity/trivy-action` and every tag
of `setup-trivy` were force-pushed to a credential stealer. Trivy v0.69.4
binaries and some images were malicious as well. Lyrust therefore:

- pins `trivy-action` to the post-incident release v0.36.0 by commit SHA
  (`ed142fd0673e97e23eac54620cfb913e5ce36c25`, verified with `git ls-remote`);
- sets the Trivy binary version explicitly (v0.76.2);
- passes no secrets to the scan job.

The general lesson: tags are mutable, and only commit SHAs are references.

## 4. Choices that need maintainer review

| Choice | Reason | Alternative |
| --- | --- | --- |
| gitleaks binary instead of `gitleaks-action` | The action runs on Node 20, which GitHub removed from hosted runners; organizations also need a license key | `gitleaks-action` v3 |
| `cargo audit` CLI instead of `rustsec/audit-check` | `audit-check` has not had a release since 2024 (Node 20) | Rely only on `cargo deny check advisories` |
| CodeQL limited to `actions` | Only workflows exist; Rust and TypeScript are added when evaluated | Enable `rust` now |
| CodeQL on private repositories | Requires GitHub Advanced Security | Disable `codeql.yml` until the repository is public |

## 5. Exceptions and overrides log

Each exception records what, why, and when to remove it.

| Date | Item | Exception | Reason | Remove when |
| --- | --- | --- | --- | --- |
| 2026-12-10 | `serde_json` 1.0.157, `serde`/`serde_core`/`serde_derive` 1.0.230 | Adopted before the 7-day cooldown (published 2026-12-07/08) | RUSTSEC-2026-0649, -0650 and -0659 affect `serde_json` ≤ 1.0.156, and `serde` 1.0.229 was yanked. Only `xtask` (tooling) uses them; the security fix outweighs the cooldown | Automatically: these versions pass the cooldown on 2026-12-15 |
| 2026-12-10 | npm `cross-spawn` → 7.1.2 (pnpm `overrides`) | Forced above the range requested by `eslint` | GHSA-ghv9-86vm-4v8m (critical), GHSA-m6qr-m48x-3xhh, GHSA-w3gc-668g-rf8f. Build-time only (`wxt`, `addons-linter`), not shipped | `eslint` requires `cross-spawn` ≥ 7.1.1 |
| 2026-12-10 | npm `css-what` → 8.1.0 (pnpm `overrides`) | Major jump for `css-select` 5 via `cheerio` | GHSA-4x64-245j-54h4, GHSA-2xp8-p559-r942, GHSA-9j36-46c5-8qff. Build-time only (`web-ext` linter, `linkedom`). `web-ext lint`, builds and E2E verified with the override | `cheerio` and `linkedom` depend on `css-what` ≥ 8.1.0 |

Trivy skips development dependencies by default, so GitHub's Dependabot
alerts are what caught the npm advisories. Keep Dependabot alerts enabled.

## 6. Planned (later phases)

- SBOM (CycloneDX) for every distributable: `cargo-cyclonedx` for Rust plus
  the pnpm dependency graph (Phase 3).
- Build provenance and signing through GitHub artifact attestations (OIDC),
  with release jobs behind protected environments (Phase 6).
- `allowBuilds` review for each JavaScript dependency with install scripts.
- Dependency review on pull requests if the repository becomes public.

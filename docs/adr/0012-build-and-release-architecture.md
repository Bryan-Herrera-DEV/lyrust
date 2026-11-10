# ADR-0012: Build and Release Architecture (Browser)

- Status: Proposed
- Date: 2026-12-03
- Deciders: Lyrust maintainers (pending review)

## Context

Lyrust will ship separate artifacts for Chrome Web Store, Microsoft Edge
Add-ons and Firefox AMO. Facts that shape the build and release design:

- AMO requires a sources archive reproducible on its reviewers' environment:
  Ubuntu 24.04 ARM64 with Node 24.14.0.
- The build mixes the Rust toolchain (pinned 1.100.1, building for
  `wasm32-unknown-unknown` with wasm-bindgen) with Node 24 LTS (pinned
  24.23.0), pnpm 11.29.0 and WXT 0.21.5.
- No distributable artifact exists yet (Phase 0), so release automation is
  designed here but not yet configured.
- Desktop artifacts are out of scope (deferred).

Supply-chain incidents in the ecosystem shape the controls: the
`tj-actions/changed-files` compromise (2025) and the `trivy-action` tag hijack
(March 2026, GHSA-69fq-xp46-6x23).

## Decision drivers

- Reproducible, verifiable artifacts with provenance.
- No accidental publishing; humans authorize store releases.
- Small, reviewable changes and automated, auditable versioning.
- A defensible supply chain: pinned inputs, a cooldown on new releases.

## Considered options

1. **Trunk-based development, Conventional Commits, Release Please, and
   GitHub-built artifacts with attestations; manual store submission
   (chosen).**
   - Pros: automated changelog and SemVer; release PRs are reviewable;
     provenance through OIDC without long-lived secrets; publishing stays
     deliberate.
   - Cons: manual store steps; a commit-message discipline to follow.
2. **semantic-release with fully automated publishing.**
   - Pros: zero-touch releases.
   - Cons: publishes on merge, which contradicts the "explicit release
     authorization" rule; store credentials would live in CI.
3. **Manual tagging and changelogs.**
   - Pros: no tooling.
   - Cons: error-prone, inconsistent, and no provenance by default.

## Decision

Adopt option 1:

- **Branching**: trunk-based on `main` with short-lived branches. `main` is
  protected: it requires `CI success` and the security checks, a linear
  history, and no force pushes.
- **Commits**: Conventional Commits. **Versioning**: SemVer.
- **Release Please** is *proposed*. It is configured when the first
  distributable artifact exists (Phase 3), not before. Release PRs carry the
  changelog and version bumps.
- **Dependencies**:
  - Renovate is the primary updater: 7-day `minimumReleaseAge`, GitHub
    Actions pinned to commit SHAs with semver comments, a Rust toolchain
    regex manager, and justfile pins.
  - pnpm enforces `minimumReleaseAge: 10080` minutes,
    `trustPolicy: no-downgrade`, `blockExoticSubdeps: true`,
    `strictDepBuilds: true`, `engineStrict: true` and exact versions.
  - `Cargo.lock` and `pnpm-lock.yaml` are committed, and all builds use
    `--locked` or `--frozen-lockfile`.
- **Artifacts**, one per browser target:
  - `wxt zip` for Chrome and Edge.
  - `wxt zip -b firefox` for the extension plus the AMO sources zip, with a
    sources README documenting the pinned toolchains and build commands.
- **Release workflow** (Phase 3 and Phase 6):
  - Builds artifacts from a tag on `main` on GitHub-hosted runners.
  - Generates SBOMs: Rust via `cargo-cyclonedx` (available through
    `taiki-e/install-action`), JS via a CycloneDX tool chosen in Phase 6.
  - Produces **GitHub artifact attestations** (SLSA provenance via OIDC,
    `id-token: write` only in that job) and uploads artifacts to the GitHub
    Release.
  - The publishing job runs in a protected **environment** with required
    reviewers. Secrets are never exposed to pull-request workflows.
- **Store publishing is never automatic.** Submission to Chrome, Edge or AMO
  requires explicit release authorization: manual, or an approved environment
  deployment.

```mermaid
flowchart LR
  PR[PR + CI + security gates] --> M[main]
  M --> RP[Release Please PR]
  RP -->|merge| T[tag vX.Y.Z]
  T --> B[build per browser + SBOM + attestation]
  B --> GH[GitHub Release]
  GH -->|approved environment / manual| S[Chrome / Edge / AMO]
```

## Consequences

### Positive

- Every published artifact traces back to a commit, a workflow and an SBOM.
- Accidental releases are structurally prevented.
- Dependency updates are batched, cooled down and reviewed.

### Negative

- The 7-day cooldown delays urgent security fixes. Those need a manual
  override, recorded in the pull request.
- Store review timelines are outside our control. Manual steps need runbooks
  (backlog).
- Cross-architecture WASM reproducibility (x86_64 CI versus ARM64 AMO) is
  unverified.

### Risks and mitigations

- *Compromised action or dependency*: SHA pins, cooldowns, Trivy, cargo-deny,
  zizmor, and a minimal set of third-party actions.
- *Non-reproducible AMO build*: a reproducibility check job on ARM64
  (backlog), plus the pinned toolchain documented in the sources README.

## Compliance and verification

- zizmor gates workflow changes. Renovate's dependency dashboard tracks
  pending updates.
- Release checklist and runbooks are written in Phase 3 and Phase 6 and
  tracked in the [backlog](../roadmap/backlog.md).

## Revisit triggers

- Store APIs plus environment protection make gated automated submission
  safe and desirable.
- Release Please no longer fits (for example multi-package independent
  versioning).
- The reproducibility check fails across architectures.

## References

- [Supply chain](../security/supply-chain.md)
- [Quality gates](../engineering/quality-gates.md)
- [Development guide](../engineering/development.md)
- ADR-0005, ADR-0011

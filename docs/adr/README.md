# Architecture Decision Records

This directory holds Lyrust's Architecture Decision Records (ADRs). An ADR
captures one significant decision: its context, the options considered, the
outcome and the consequences we accept. ADRs explain *why* the code looks the
way it does. The code and the other docs explain *what* it does.

## Index

| ADR | Title | Status | Date |
| --- | --- | --- | --- |
| [0001](0001-rust-core-and-platform-harnesses.md) | Rust Core and Platform Harnesses | Proposed | 2026-12-03 |
| [0002](0002-hexagonal-modular-architecture.md) | Hexagonal Modular Architecture | Proposed | 2026-12-03 |
| [0003](0003-local-first-storage-and-processing.md) | Local-First Storage and Processing | Proposed | 2026-12-03 |
| [0004](0004-webassembly-browser-runtime.md) | WebAssembly Browser Runtime | Proposed | 2026-12-03 |
| [0005](0005-wxt-browser-extension-toolchain.md) | WXT Browser Extension Toolchain | Proposed | 2026-12-03 |
| 0006 | Tauri Desktop Runtime | **Reserved / Deferred** | 2026-12-03 |
| [0007](0007-playback-and-lyrics-provider-contracts.md) | Playback and Lyrics Provider Contracts | Proposed | 2026-12-03 |
| [0008](0008-deterministic-synchronization-engine.md) | Deterministic Synchronization Engine | Proposed | 2026-12-03 |
| [0009](0009-spotify-compliance-and-integration-boundaries.md) | Spotify Compliance and Integration Boundaries | Proposed | 2026-12-03 |
| [0010](0010-security-and-credential-storage.md) | Security and Credential Storage (browser) | Proposed | 2026-12-03 |
| [0011](0011-testing-and-quality-gates.md) | Testing and Quality Gates | Proposed | 2026-12-03 |
| [0012](0012-build-and-release-architecture.md) | Build and Release Architecture (browser) | Proposed | 2026-12-03 |

**ADR-0006, Tauri Desktop Runtime: Reserved / Deferred.** The product owner put
desktop out of scope on 2026-12-03, so no decision is recorded. The number is
reserved so later references stay stable. Do not create the file until desktop
work is explicitly brought back into scope.

## Statuses

- **Proposed**: drafted, awaiting maintainer review. All Phase 0 ADRs start
  here, and none of them is binding until accepted.
- **Accepted**: reviewed and binding. Code and docs must conform.
- **Superseded by ADR-NNNN**: replaced. The old file stays unchanged except
  for its status line and a link forward.
- **Rejected**: considered and declined. Kept for the record.
- **Reserved / Deferred**: number allocated, no decision yet.

## How to propose an ADR

1. Copy [template.md](template.md) to `NNNN-short-kebab-title.md`, using the
   next free number.
2. Fill in every section. List real alternatives with honest trade-offs, and
   give concrete revisit triggers.
3. Open a pull request titled `docs(adr): propose ADR-NNNN <title>` that
   updates this index.
4. Once a maintainer approves, change the status to **Accepted** in the same
   pull request or a follow-up one.

## How to change a decision

- Never rewrite the substance of an Accepted ADR. Write a new ADR that
  supersedes it. Then set the old ADR's status to `Superseded by ADR-NNNN` and
  link the new one back to it.
- Corrections that keep the decision intact, such as typos, broken links or
  clarifications, can be edited in place. Note them in the commit message.
- A pull request that contradicts an Accepted ADR must also supersede it.
  Reviewers reject drift that is not recorded.

## Related documents

- [Architecture overview](../architecture/overview.md)
- [Dependency rules](../architecture/dependency-rules.md)
- [Threat model](../security/threat-model.md)
- [Supply chain](../security/supply-chain.md)
- [Spotify compliance assessment](../compliance/spotify.md)
- [Technology assessment](../engineering/technology-assessment.md)
- [Quality gates](../engineering/quality-gates.md)
- [Backlog](../roadmap/backlog.md)

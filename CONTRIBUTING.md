# Contributing to Lyrust

Thank you for helping. Lyrust is engineered as a long-lived product: small,
verified changes beat large, clever ones.

## Workflow

1. **Trunk-based.** Branch from `main` with a short-lived branch
   (`feat/lrc-parser`, `fix/sync-seek`), and open a pull request early.
2. **One concern per PR.** If a PR description needs "and also", split it.
3. **Green before review.** `just check` passes locally. Run `just coverage`
   when you touch critical crates and `just security` when you change
   dependencies or workflows.
4. **Docs in the same PR.** Update the architecture docs, ADRs or backlog
   when behavior or a decision changes.
5. **Review.** At least one maintainer approval and the `CI success` check.
   Branch protection enforces both once configured (backlog P0-G2).

## Commit messages

[Conventional Commits](https://www.conventionalcommits.org/):

```text
feat(sync): estimate position from snapshot and monotonic clock
fix(lyrics): reject timestamps beyond the configured bound
docs(adr): accept ADR-0008
ci: pin trivy-action by commit SHA
chore(deps): update rust toolchain to 1.100.1
```

Common scopes: `domain`, `sync`, `lyrics`, `ports`, `app`, `protocol`, `wasm`,
`extension`, `ui`, `xtask`, `ci`, `deps`, `adr`.

Breaking changes use `!` (`feat(protocol)!: …`) and a `BREAKING CHANGE:`
footer. Versions follow SemVer.

## Decisions

Architecturally significant changes need an ADR (`docs/adr/template.md`).
An ADR starts as *Proposed*, and maintainers move it to *Accepted*. Do not
silently contradict an accepted ADR: supersede it.

## Content and legal

- Lyrics fixtures must be original or explicitly licensed. Never commit
  copyrighted lyrics.
- Never add code that circumvents a platform's terms, DRM or private APIs.
- Contributions are accepted under the project license once one is chosen
  (backlog P0-L1). Until then, do not open external contributions.

## Reporting security issues

Do not use public issues. See [SECURITY.md](SECURITY.md).

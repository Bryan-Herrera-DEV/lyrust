# ADR-0010: Security and Credential Storage (Browser)

- Status: Proposed
- Date: 2026-12-03
- Deciders: Lyrust maintainers (pending review)

## Context

The extension runs in several trust zones:

- The background context (Chrome service worker or Firefox event page).
- Extension pages (popup, options).
- Content scripts living inside arbitrary, potentially hostile web pages.

Future providers may need OAuth tokens (ADR-0009), but no credential-bearing
provider exists yet. Browser constraints:

- `storage.session` is in memory (10 MB), cleared on restart, reload, update
  or disable, and hidden from content scripts by default.
- `storage.local` persists in plain form on disk.
- Browsers expose no OS keychain to extensions.
- The Chrome service worker can be killed after 30 s idle.

Desktop credential storage (an OS keychain) is out of scope because desktop is
deferred. This ADR covers the browser only.

## Decision drivers

- A compromised or malicious web page must not obtain credentials or drive
  privileged actions.
- Least privilege: permissions, host permissions, CSP.
- No secrets in artifacts, logs or diagnostics.
- Users can disconnect and delete everything.

## Considered options

1. **Background-only credential custody in `storage.session`, with an opt-in
   refresh token in `storage.local` (chosen).**
   - Pros: tokens never reach content scripts; session storage limits the
     exposure window; the user decides on persistence.
   - Cons: the user must re-authenticate after a restart unless they opt in
     to persistence.
2. **Persist all tokens in `storage.local` by default.**
   - Pros: the best convenience.
   - Cons: tokens sit at rest in the profile directory, a larger blast radius
     if the profile is compromised.
3. **Encrypt tokens with a key derived from a user passphrase (WebCrypto).**
   - Pros: real protection at rest.
   - Cons: passphrase UX friction; the key must also live somewhere while
     unlocked; complexity disproportionate to a 1-hour access token.
4. **Keep tokens only in background memory.**
   - Pros: nothing at rest.
   - Cons: they are lost every time the worker is killed (30 s idle), which
     would mean constant re-authentication.

## Decision

Adopt option 1, with these rules:

- **Custody**:
  - Access and refresh tokens live only in the background context, behind a
    `CredentialStore` port (ADR-0007).
  - Access tokens go in `storage.session` with its default access level, which
    keeps them out of content scripts.
  - Refresh tokens are persisted in `storage.local` only with explicit user
    opt-in ("stay connected"). Otherwise they stay in session storage.
- **Content scripts never receive tokens**, provider identifiers beyond what
  rendering needs, or privileged capabilities. They render overlay state and
  send typed, validated requests.
- **Message validation**: every message crossing the content script, popup,
  background or WASM boundary carries a protocol version and a request ID, is
  schema-validated, and gets a typed error response. Background handlers
  check `sender` (the extension's own ID and expected contexts) and never
  trust page-originated data.
- **No HTML injection**: lyrics and metadata are rendered as text, never as
  HTML (no `innerHTML` or `{@html}` on untrusted data).
- **CSP**: `script-src 'self' 'wasm-unsafe-eval'; object-src 'self'` for
  extension pages. No remote code, no `unsafe-eval`, no CDN scripts.
- **Permissions**: the minimal set, each justified in docs. Host permissions
  are narrow and preferably optional, requested at runtime. Broad host
  permissions need an ADR.
- **Secrets in source**: there are no client secrets (PKCE public client).
  Client IDs are a Spotify "Security Code" (ADR-0009) and are never committed.
  Gitleaks runs in CI over the full history.
- **Logging**: `tracing` with sanitized fields. Never log tokens, codes,
  credentials, track identifiers tied to a user, or full lyrics. Domain errors
  already omit the rejected values.
- **Disconnect and delete**: revoke or forget tokens, wipe provider data, and
  clear caches, all in one user action.

## Consequences

### Positive

- The biggest browser threat, a hostile page, gets no credential path.
- The exposure window for access tokens is short by default.

### Negative

- Re-authentication after a browser restart unless the user opts in.
- Validation code at every boundary to write and test.
- Tokens persisted after opt-in are protected only by the OS user account
  and profile protections.

### Risks and mitigations

- *A future feature needs tokens in content scripts*: forbidden. Route the
  request through the background instead.
- *Permission creep*: every manifest permission change needs a matching
  docs and threat-model update in the same pull request.

## Compliance and verification

- CI: gitleaks (full history), zizmor, CodeQL, cargo-deny, Trivy.
- Phase 3: protocol fuzz and negative tests, manifest permission snapshot
  tests, `web-ext lint`.
- The [threat model](../security/threat-model.md) is updated per feature.

## Revisit triggers

- Browsers expose a credential vault API to extensions.
- A provider requires long-lived credentials, or confidential clients become
  possible.
- Desktop comes back into scope (OS keychain; ADR-0006).

## References

- [Threat model](../security/threat-model.md)
- [Supply chain](../security/supply-chain.md)
- ADR-0003, ADR-0004, ADR-0009

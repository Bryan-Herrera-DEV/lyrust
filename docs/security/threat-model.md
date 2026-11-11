# Threat model

Status: **Initial (Phase 0)**, 2026-12-03. Method: STRIDE over the target
browser architecture ([overview](../architecture/overview.md)). Update it in
the phase that introduces each component; reviewers check that new boundaries
appear here.

Scope: browser extension (Chrome, Edge, Firefox; MV3), the build pipeline and
the repository. Desktop is out of scope.

## 1. Assets

| Asset | Sensitivity | Notes |
| --- | --- | --- |
| OAuth tokens (Phase 4, if ever enabled) | High | Access tokens last 1 hour; refresh tokens up to 6 months |
| Provider client ID | Medium | Spotify treats it as a "Security Code" |
| Listening activity (current track, timestamps) | Medium (personal data) | Never persisted by default |
| User-supplied lyrics files | Medium (copyright, privacy) | May be copyrighted; stays local |
| Settings and overlay preferences | Low | Versioned schema |
| Extension code and update channel | High (integrity) | Compromise affects every user |
| CI secrets and signing credentials (Phase 6) | High | Not present in Phase 0 |

## 2. Trust boundaries

```mermaid
flowchart LR
  subgraph Untrusted
    WEB["Web page DOM / page scripts"]
    FILE["User-supplied files"]
    NET["Network responses"]
  end
  subgraph Extension
    CS["Content script (isolated world)"]
    BG["Background + WASM core"]
    UI["Popup / options"]
    ST[("storage.local / IndexedDB")]
  end
  WEB -- B1: DOM events, mutations --> CS
  CS -- B2: runtime messages --> BG
  UI -- B3: runtime messages --> BG
  BG -- B4: JS ↔ WASM calls --> BG
  FILE -- B5: parsing --> BG
  NET -- B6: provider APIs --> BG
  BG -- B7: persistence --> ST
```

## 3. Threats and mitigations

| ID | Boundary | STRIDE | Threat | Mitigation (status) |
| --- | --- | --- | --- | --- |
| T1 | B1 | Tampering, Elevation | A hostile page manipulates the overlay or injects markup through lyrics text | Overlay in a Shadow DOM; text rendered through `textContent` and never as HTML; no `innerHTML` with data (planned, Phase 2–3) |
| T2 | B1 | Information disclosure | A page reads extension state through the DOM or `web_accessible_resources` | Keep WASM and state in the background; expose no resources unless required (ADR-0004) |
| T3 | B2/B3 | Spoofing, Tampering | Messages are forged or malformed, including from other extensions | Validate sender (`sender.id`, tab origin); versioned protocol with schemas; reject unknown fields; request IDs (planned, Phase 2–3) |
| T4 | B2 | Information disclosure | A compromised content script obtains tokens | Content scripts never receive credentials; the background makes provider calls (ADR-0010) |
| T5 | B4 | Denial of service | Oversized or adversarial inputs exhaust WASM memory or CPU | Input size limits, bounded parsers, no unbounded allocation in hot paths, fuzzing (Phase 1) |
| T6 | B5 | Tampering, DoS | Malicious LRC files (huge, deeply nested, invalid UTF-8, extreme timestamps) | Size and line limits, checked arithmetic, property tests and fuzzing (Phase 1) |
| T7 | B6 | Spoofing, Tampering | Spoofed OAuth callbacks, CSRF on the redirect, code interception | PKCE S256, strict `state` validation, exact redirect URI (ADR-0010, Phase 4) |
| T8 | B6 | DoS, Repudiation | Rate-limit bans, runaway polling | Respect `Retry-After`, bounded retries with jitter, refresh cadence separate from rendering (ADR-0008) |
| T9 | B7 | Tampering | Corrupted or old-schema storage crashes the extension | Versioned schemas, migrations, validation on read, safe fallback to defaults (Phase 3) |
| T10 | B7 | Information disclosure | Listening history accumulates on disk | No history by default; in-memory metadata; data deletion control (ADR-0003) |
| T11 | Diagnostics | Information disclosure | Tokens, lyrics or personal data leak into logs | Sanitized `tracing` fields; identifier errors never echo values (implemented in `lyrust-domain`); diagnostic export only with consent and redaction |
| T12 | Supply chain | Tampering | Compromised dependency, action or toolchain (for example the Trivy tag hijack of March 2026) | SHA-pinned actions, 7-day release cooldown, cargo-deny, cargo-audit, pnpm trust policy, lockfiles (implemented, see [supply-chain.md](supply-chain.md)) |
| T13 | Supply chain | Tampering | Remote code loaded at runtime | MV3 forbids remote code; CSP `script-src 'self' 'wasm-unsafe-eval'` only; everything bundled (planned, Phase 3) |
| T14 | CI | Elevation | Untrusted pull requests reach secrets or poison caches | `permissions: {}` by default; per-job least privilege; no `pull_request_target`; caches written only on `main`; `persist-credentials: false` (implemented) |
| T15 | Repository | Information disclosure | Secrets committed | gitleaks on full history in CI; `.gitignore` covers env files and keys (implemented) |
| T16 | Store release | Spoofing | Unauthorized publication | No automatic publishing; protected environments; manual authorization (planned, Phase 6) |

## 4. Privacy and compliance threats

- **Provider policy breach** (for example Spotify lyrics synchronization).
  Mitigated by capability gating and the compliance gate
  ([spotify.md](../compliance/spotify.md), ADR-0009).
- **Copyright exposure from lyrics.** Lyrust does not bundle or fetch lyrics.
  Users supply files and the product keeps them local; fixtures are original.

## 5. Residual risks and open items

- Browser vendors can change MV3 lifetime and CSP rules. CI must run against
  real browser runtimes (Phase 3).
- Firefox content scripts on pages with strict CSP: WASM must stay in the
  background. Verify in Phase 3.
- No security review by a second person has happened yet. One is required
  before any store release (Phase 6).

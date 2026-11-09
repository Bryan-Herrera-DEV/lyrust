# Security policy

## Supported versions

Lyrust has not been released. Until a first release, only the `main` branch
receives security fixes.

## Reporting a vulnerability

Please **do not open a public issue**. Use GitHub's private vulnerability
reporting instead: **Security → Report a vulnerability** on this repository.

Include:

- the affected component (extension, WASM core, build or CI) and version or commit;
- reproduction steps or a proof of concept;
- the impact as you understand it.

Maintainers aim to acknowledge reports within 5 business days and to agree on
a disclosure timeline with the reporter. Credit is given unless you ask
otherwise.

## Scope

In scope:

- the browser extension and its WASM core;
- the build, CI and release pipeline in this repository;
- handling of credentials, personal data and user-supplied files.

Out of scope:

- vulnerabilities in third-party services (report them to the vendor);
- findings that require a compromised browser or operating system;
- reports that only list scanner output without a demonstrated impact.

## Our commitments

- No remote code: everything that executes ships inside the extension package.
- No telemetry or listening history by default.
- No reverse engineering of private provider APIs and no circumvention of
  platform restrictions.

See [docs/security/threat-model.md](docs/security/threat-model.md) and
[docs/security/supply-chain.md](docs/security/supply-chain.md).

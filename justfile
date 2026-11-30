# Lyrust task runner — the canonical entry point for developers, agents and CI.
# Run `just` to list recipes. Recipes exist only for capabilities that exist;
# upcoming recipes (dev-playground, test-wasm) are tracked in
# docs/roadmap/backlog.md.

set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-NonInteractive", "-Command"]

export RUSTDOCFLAGS := "-D warnings"

# ---------------------------------------------------------------------------
# Pinned developer tools (crates.io). This is the single source of truth:
# `just bootstrap` installs them, `just doctor` checks them, and CI installs
# them from `just --evaluate tools`. Renovate updates the versions.
# ---------------------------------------------------------------------------

# renovate: datasource=crate depName=just
just_pin := "just@1.59.0"

# renovate: datasource=crate depName=cargo-nextest
nextest_pin := "cargo-nextest@0.9.152"

# renovate: datasource=crate depName=cargo-llvm-cov
llvm_cov_pin := "cargo-llvm-cov@0.9.2"

# renovate: datasource=crate depName=cargo-deny
deny_pin := "cargo-deny@0.22.1"

# renovate: datasource=crate depName=cargo-audit
audit_pin := "cargo-audit@0.23.0"

# renovate: datasource=crate depName=zizmor
zizmor_pin := "zizmor@1.33.1"

# Must equal the `wasm-bindgen` crate version in Cargo.toml exactly.
# renovate: datasource=crate depName=wasm-bindgen-cli
wasm_bindgen_pin := "wasm-bindgen-cli@0.2.130"

cargo_tools := nextest_pin + " " + llvm_cov_pin + " " + deny_pin + " " + audit_pin + " " + zizmor_pin + " " + wasm_bindgen_pin
tools := just_pin + " " + cargo_tools

# Comma-separated form consumed by taiki-e/install-action in CI.
ci_tools := replace(cargo_tools, " ", ",")

# Crates that must compile for the browser (wasm32-unknown-unknown).
wasm_crates := "--package lyrust-domain --package lyrust-lyrics --package lyrust-sync --package lyrust-wasm"

# Critical crates held to the coverage gate.
coverage_crates := "--package lyrust-domain --package lyrust-lyrics --package lyrust-sync"

# Minimum line coverage for critical crates (docs/engineering/quality-gates.md).
coverage_min := "90"

# The browser extension package (pnpm workspace filter).
ext := "pnpm --filter @lyrust/browser-extension"

# List available recipes.
default:
    @just --list --unsorted

# ---------------------------------------------------------------------------
# Setup
# ---------------------------------------------------------------------------

# Install the pinned Rust toolchain, developer tools and JS dependencies.
[group('setup')]
bootstrap:
    rustup toolchain install
    cargo install --locked {{ tools }}
    pnpm install --frozen-lockfile

# Check that local tools match the pinned versions.
[group('setup')]
doctor:
    cargo xtask doctor {{ tools }}

# ---------------------------------------------------------------------------
# Quality
# ---------------------------------------------------------------------------

# Format all Rust code.
[group('quality')]
fmt:
    cargo fmt --all

# Verify formatting without changing files.
[group('quality')]
fmt-check:
    cargo fmt --all --check

# Clippy (native and wasm32, warnings are errors) and architecture rules.
[group('quality')]
lint:
    cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
    cargo clippy {{ wasm_crates }} --target wasm32-unknown-unknown --all-features --locked -- -D warnings
    cargo xtask arch

# Run unit, property and doc tests.
[group('quality')]
test:
    cargo nextest run --workspace --all-features --locked
    cargo test --workspace --doc --all-features --locked

# Enforce line coverage on critical crates.
[group('quality')]
coverage:
    cargo llvm-cov nextest {{ coverage_crates }} --all-features --locked --fail-under-lines {{ coverage_min }}

# Build API docs; rustdoc warnings are errors.
[group('quality')]
docs:
    cargo doc --workspace --no-deps --all-features --locked

# Every local quality gate that CI runs on each pull request.
[group('quality')]
check: fmt-check lint test check-wasm docs check-ext

# ---------------------------------------------------------------------------
# Security
# ---------------------------------------------------------------------------

# Dependency advisories, licenses, bans, sources; workflow SAST; secret scan.
[group('security')]
security: audit-deps audit-workflows scan-secrets

# cargo-deny (advisories, bans, licenses, sources) and cargo-audit.
[group('security')]
audit-deps:
    cargo deny --locked check
    cargo audit --deny warnings

# Static analysis of GitHub Actions workflows.
[group('security')]
audit-workflows:
    {{ require("zizmor") }} --min-severity low .github/workflows

# Scan git history for committed secrets (requires gitleaks on PATH).
[group('security')]
scan-secrets:
    {{ require("gitleaks") }} git --redact --no-banner --exit-code 1 .

# ---------------------------------------------------------------------------
# Build
# ---------------------------------------------------------------------------

# Compile the browser-targeted crates for wasm32-unknown-unknown (release).
[group('build')]
check-wasm:
    cargo build {{ wasm_crates }} --target wasm32-unknown-unknown --release --locked

# Build the WASM core and generate JS bindings into packages/lyrust-wasm/pkg.
[group('build')]
wasm:
    cargo build --package lyrust-wasm --target wasm32-unknown-unknown --release --locked
    {{ require("wasm-bindgen") }} --target web --out-dir packages/lyrust-wasm/pkg --out-name lyrust_wasm target/wasm32-unknown-unknown/release/lyrust_wasm.wasm

# Build every workspace crate natively and the browser crates for wasm32.
[group('build')]
build: check-wasm
    cargo build --workspace --all-features --locked

# ---------------------------------------------------------------------------
# Browser extension (Chrome, Edge, Firefox — Manifest V3)
# ---------------------------------------------------------------------------

# Run the extension in Chrome with live reload.
[group('extension')]
dev-chrome: wasm
    {{ ext }} run dev:chrome

# Run the extension in Firefox (MV3) with live reload.
[group('extension')]
dev-firefox: wasm
    {{ ext }} run dev:firefox

# Type-check (svelte-check, warnings are errors) and unit-test the extension.
[group('extension')]
check-ext: wasm
    {{ ext }} run typecheck
    {{ ext }} run test

# Production builds for Chrome, Edge and Firefox (.output/<browser>-mv3).
[group('extension')]
build-ext: wasm
    {{ ext }} run build:chrome
    {{ ext }} run build:edge
    {{ ext }} run build:firefox

# Store-ready zips for every browser, plus the Firefox sources zip for AMO.
[group('extension')]
zip-ext: wasm
    {{ ext }} run zip:chrome
    {{ ext }} run zip:edge
    {{ ext }} run zip:firefox

# Mozilla's add-on linter on the Firefox build (the checks AMO runs).
[group('extension')]
lint-firefox: build-ext
    {{ ext }} run lint:firefox

# End-to-end tests in Playwright Chromium against the built Chrome extension.
[group('extension')]
test-e2e: build-ext
    {{ ext }} exec playwright install chromium
    {{ ext }} run test:e2e

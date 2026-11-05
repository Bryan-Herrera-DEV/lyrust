# syntax=docker/dockerfile:1
# Lyrust development container.
# Versions mirror rust-toolchain.toml, .node-version and package.json; cargo
# tools come from the justfile via `just bootstrap` (postCreateCommand).
FROM mcr.microsoft.com/devcontainers/base:3.0.9-ubuntu24.04@sha256:92164bd01e0a8578ac68ccd4466a472fee8dde530d25741a377487f545884bd5

ARG TARGETARCH

# renovate: datasource=node-version depName=node
ARG NODE_VERSION=24.23.0
ARG NODE_SHA256_AMD64=2fc22187ff0f84142061112bb34fa8e1f5161172f0735b8aa98ba45917fa2369
ARG NODE_SHA256_ARM64=2887a787e600588c0bac69748f8544b5627aff1e6957634225e6f59940297d7b

# renovate: datasource=github-tags depName=rust-lang/rustup
ARG RUSTUP_VERSION=1.29.3
ARG RUSTUP_SHA256_AMD64=b1c8cb14e30889e7e2999e6b69e62d9e9b9ffc0f4df8180564d306d9680e6c55
ARG RUSTUP_SHA256_ARM64=9f608c142e0e38a78957d0661ba1dfaf0b6fb37184cfaa4b9a0aa57af6184282

SHELL ["/bin/bash", "-euo", "pipefail", "-c"]

# C toolchain and linker for Rust build scripts and native targets.
RUN apt-get update \
 && apt-get install -y --no-install-recommends build-essential pkg-config xz-utils ca-certificates curl \
 && rm -rf /var/lib/apt/lists/*

# Node.js from the official release, verified against the pinned checksum.
# Corepack (bundled with Node.js 24) provides the pnpm version pinned in package.json.
RUN case "${TARGETARCH}" in \
      amd64) arch=x64;   sha="${NODE_SHA256_AMD64}" ;; \
      arm64) arch=arm64; sha="${NODE_SHA256_ARM64}" ;; \
      *) echo "unsupported architecture: ${TARGETARCH}" >&2; exit 1 ;; \
    esac \
 && archive="node-v${NODE_VERSION}-linux-${arch}.tar.xz" \
 && curl --fail --silent --show-error --location --proto '=https' --tlsv1.2 \
      --output "/tmp/${archive}" "https://nodejs.org/dist/v${NODE_VERSION}/${archive}" \
 && echo "${sha}  /tmp/${archive}" | sha256sum --check --strict \
 && tar -xJf "/tmp/${archive}" -C /usr/local --strip-components=1 --no-same-owner \
 && rm "/tmp/${archive}" \
 && corepack enable pnpm \
 && node --version

USER vscode
ENV RUSTUP_HOME=/home/vscode/.rustup \
    CARGO_HOME=/home/vscode/.cargo \
    PATH=/home/vscode/.cargo/bin:${PATH} \
    COREPACK_ENABLE_DOWNLOAD_PROMPT=0

# rustup only; the pinned toolchain comes from rust-toolchain.toml at bootstrap.
RUN case "${TARGETARCH}" in \
      amd64) triple=x86_64-unknown-linux-gnu;  sha="${RUSTUP_SHA256_AMD64}" ;; \
      arm64) triple=aarch64-unknown-linux-gnu; sha="${RUSTUP_SHA256_ARM64}" ;; \
      *) echo "unsupported architecture: ${TARGETARCH}" >&2; exit 1 ;; \
    esac \
 && curl --fail --silent --show-error --location --proto '=https' --tlsv1.2 \
      --output /tmp/rustup-init \
      "https://static.rust-lang.org/rustup/archive/${RUSTUP_VERSION}/${triple}/rustup-init" \
 && echo "${sha}  /tmp/rustup-init" | sha256sum --check --strict \
 && chmod +x /tmp/rustup-init \
 && /tmp/rustup-init -y --no-modify-path --profile minimal --default-toolchain none \
 && rm /tmp/rustup-init \
 && rustup --version

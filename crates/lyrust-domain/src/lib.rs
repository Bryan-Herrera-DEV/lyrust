//! Lyrust domain model.
//!
//! This crate is the innermost layer of the hexagonal architecture
//! (see `docs/architecture/overview.md`). It must stay free of I/O, browser
//! APIs, WebAssembly bindings, provider SDKs, HTTP clients and clocks. The
//! automated rule set in `xtask` enforces its dependency allowlist.
//!
//! Phase 0 status: this crate contains only validated identifier types, which
//! act as a walking skeleton for the toolchain, lint, test, coverage, WASM and
//! architecture gates. The rest of the domain model is Phase 1 work
//! (`docs/roadmap/backlog.md`).

mod identifier;

pub use identifier::{IdentifierError, IdentifierKind, ProviderId, TrackId};

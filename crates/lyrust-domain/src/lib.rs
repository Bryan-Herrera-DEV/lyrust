//! Lyrust domain model.
//!
//! This crate is the innermost layer of the hexagonal architecture
//! (see `docs/architecture/overview.md`). It must stay free of I/O, browser
//! APIs, WebAssembly bindings, provider SDKs, HTTP clients and clocks. The
//! automated rule set in `xtask` enforces its dependency allowlist.
//!
//! Contents: validated identifiers, time values in explicit units
//! (milliseconds) and the canonical lyrics representation.

mod identifier;
mod lyrics;
mod time;

pub use identifier::{IdentifierError, IdentifierKind, ProviderId, TrackId};
pub use lyrics::{LyricsDocument, LyricsKind, LyricsLine, LyricsMetadata};
pub use time::{MediaDuration, MediaPosition, MonotonicInstant, SyncOffset, TimeError};

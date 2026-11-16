//! Canonical lyrics representation, independent of any file format.

use crate::time::{MediaDuration, MediaPosition};

/// Whether a document carries timing information.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LyricsKind {
    /// Every line has a start position; lines are sorted by start.
    Synced,
    /// Plain text without timing.
    Unsynced,
}

/// Descriptive metadata found in a lyrics source.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LyricsMetadata {
    /// Song title.
    pub title: Option<String>,
    /// Performing artist.
    pub artist: Option<String>,
    /// Album.
    pub album: Option<String>,
    /// Author of the lyrics file.
    pub author: Option<String>,
    /// Track length declared by the source.
    pub length: Option<MediaDuration>,
}

/// One line of lyrics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricsLine {
    start: Option<MediaPosition>,
    text: String,
}

impl LyricsLine {
    /// Start position; `None` for lines of an unsynced document.
    #[must_use]
    pub const fn start(&self) -> Option<MediaPosition> {
        self.start
    }

    /// Line text. May be empty in synced documents (instrumental gap).
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// A lyrics document in canonical form.
///
/// Invariants, upheld by the constructors:
/// - in a [`LyricsKind::Synced`] document every line has a start position and
///   lines are sorted by start (ties keep their source order);
/// - in a [`LyricsKind::Unsynced`] document no line has a start position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricsDocument {
    kind: LyricsKind,
    lines: Vec<LyricsLine>,
    metadata: LyricsMetadata,
}

impl LyricsDocument {
    /// Builds a synced document. Lines are sorted by start position; lines
    /// with equal starts keep their relative order.
    #[must_use]
    pub fn synced(lines: Vec<(MediaPosition, String)>, metadata: LyricsMetadata) -> Self {
        let mut lines: Vec<LyricsLine> = lines
            .into_iter()
            .map(|(start, text)| LyricsLine {
                start: Some(start),
                text,
            })
            .collect();
        lines.sort_by_key(|line| line.start);
        Self {
            kind: LyricsKind::Synced,
            lines,
            metadata,
        }
    }

    /// Builds an unsynced document from plain text lines.
    #[must_use]
    pub fn unsynced(lines: Vec<String>, metadata: LyricsMetadata) -> Self {
        Self {
            kind: LyricsKind::Unsynced,
            lines: lines
                .into_iter()
                .map(|text| LyricsLine { start: None, text })
                .collect(),
            metadata,
        }
    }

    /// Document kind.
    #[must_use]
    pub const fn kind(&self) -> LyricsKind {
        self.kind
    }

    /// Lines in display order.
    #[must_use]
    pub fn lines(&self) -> &[LyricsLine] {
        &self.lines
    }

    /// Source metadata.
    #[must_use]
    pub const fn metadata(&self) -> &LyricsMetadata {
        &self.metadata
    }

    /// Number of lines.
    #[must_use]
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// Whether the document has no lines.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> MediaPosition {
        MediaPosition::from_millis(ms)
    }

    #[test]
    fn synced_documents_are_sorted_stably() {
        let doc = LyricsDocument::synced(
            vec![
                (at(3_000), "c".to_owned()),
                (at(1_000), "a1".to_owned()),
                (at(2_000), "b".to_owned()),
                (at(1_000), "a2".to_owned()),
            ],
            LyricsMetadata::default(),
        );
        let order: Vec<(Option<MediaPosition>, &str)> =
            doc.lines().iter().map(|l| (l.start(), l.text())).collect();
        assert_eq!(
            order,
            vec![
                (Some(at(1_000)), "a1"),
                (Some(at(1_000)), "a2"),
                (Some(at(2_000)), "b"),
                (Some(at(3_000)), "c"),
            ]
        );
        assert_eq!(doc.kind(), LyricsKind::Synced);
        assert_eq!(doc.len(), 4);
        assert!(!doc.is_empty());
    }

    #[test]
    fn unsynced_documents_have_no_starts() {
        let metadata = LyricsMetadata {
            title: Some("T".to_owned()),
            ..LyricsMetadata::default()
        };
        let doc = LyricsDocument::unsynced(vec!["x".to_owned(), "y".to_owned()], metadata);
        assert_eq!(doc.kind(), LyricsKind::Unsynced);
        assert!(doc.lines().iter().all(|l| l.start().is_none()));
        assert_eq!(doc.metadata().title.as_deref(), Some("T"));
        assert!(LyricsDocument::unsynced(vec![], LyricsMetadata::default()).is_empty());
    }
}

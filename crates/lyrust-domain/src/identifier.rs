//! Validated identifiers for providers and tracks.
//!
//! Identifiers are opaque to the rest of the system. Validation errors never
//! echo the rejected value: track identifiers can reveal listening activity,
//! and errors end up in diagnostics.

use std::fmt;
use std::str::FromStr;

/// The identifier type that failed validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum IdentifierKind {
    /// A [`ProviderId`].
    Provider,
    /// A [`TrackId`].
    Track,
}

impl fmt::Display for IdentifierKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Provider => "provider id",
            Self::Track => "track id",
        })
    }
}

/// Reasons an identifier can be rejected.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum IdentifierError {
    /// The value is empty.
    #[error("{kind} must not be empty")]
    Empty {
        /// Identifier type being validated.
        kind: IdentifierKind,
    },
    /// The value exceeds the maximum length in bytes.
    #[error("{kind} is {len} bytes long; the maximum is {max}")]
    TooLong {
        /// Identifier type being validated.
        kind: IdentifierKind,
        /// Length of the rejected value, in bytes.
        len: usize,
        /// Maximum accepted length, in bytes.
        max: usize,
    },
    /// The value contains a character that is not allowed at that position.
    #[error("{kind} contains a disallowed character at byte offset {offset}")]
    InvalidCharacter {
        /// Identifier type being validated.
        kind: IdentifierKind,
        /// Byte offset of the first offending character.
        offset: usize,
    },
    /// The value starts or ends with a character that is not allowed there.
    #[error("{kind} starts or ends with a disallowed character")]
    InvalidBoundary {
        /// Identifier type being validated.
        kind: IdentifierKind,
    },
}

/// Stable identifier of a playback or lyrics provider, such as `mock`,
/// `local` or `spotify`.
///
/// Grammar: 1 to [`ProviderId::MAX_LEN`] bytes of lowercase ASCII letters,
/// digits and single hyphens; it starts with a letter and does not end with a
/// hyphen.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProviderId(Box<str>);

impl ProviderId {
    /// Maximum length in bytes.
    pub const MAX_LEN: usize = 32;

    /// Validates `value` and wraps it.
    ///
    /// # Errors
    ///
    /// Returns an [`IdentifierError`] when `value` does not match the grammar.
    pub fn new(value: &str) -> Result<Self, IdentifierError> {
        validate_provider(value)?;
        Ok(Self(value.into()))
    }

    /// Returns the identifier as a string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProviderId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for ProviderId {
    type Err = IdentifierError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(value)
    }
}

impl TryFrom<String> for ProviderId {
    type Error = IdentifierError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        validate_provider(&value)?;
        Ok(Self(value.into_boxed_str()))
    }
}

impl AsRef<str> for ProviderId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Provider-scoped, opaque identifier of a track.
///
/// The same `TrackId` value may refer to different tracks in different
/// providers; pair it with a [`ProviderId`] to make it globally unique.
///
/// Grammar: 1 to [`TrackId::MAX_LEN`] bytes of UTF-8 without control
/// characters and without leading or trailing whitespace.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(Box<str>);

impl TrackId {
    /// Maximum length in bytes.
    pub const MAX_LEN: usize = 256;

    /// Validates `value` and wraps it.
    ///
    /// # Errors
    ///
    /// Returns an [`IdentifierError`] when `value` does not match the grammar.
    pub fn new(value: &str) -> Result<Self, IdentifierError> {
        validate_track(value)?;
        Ok(Self(value.into()))
    }

    /// Returns the identifier as a string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TrackId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for TrackId {
    type Err = IdentifierError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(value)
    }
}

impl TryFrom<String> for TrackId {
    type Error = IdentifierError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        validate_track(&value)?;
        Ok(Self(value.into_boxed_str()))
    }
}

impl AsRef<str> for TrackId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

fn validate_length(kind: IdentifierKind, value: &str, max: usize) -> Result<(), IdentifierError> {
    if value.is_empty() {
        return Err(IdentifierError::Empty { kind });
    }
    if value.len() > max {
        return Err(IdentifierError::TooLong {
            kind,
            len: value.len(),
            max,
        });
    }
    Ok(())
}

fn validate_provider(value: &str) -> Result<(), IdentifierError> {
    const KIND: IdentifierKind = IdentifierKind::Provider;
    validate_length(KIND, value, ProviderId::MAX_LEN)?;

    let mut previous_was_hyphen = false;
    for (offset, byte) in value.bytes().enumerate() {
        let allowed = match byte {
            b'0'..=b'9' | b'-' if offset == 0 => {
                return Err(IdentifierError::InvalidBoundary { kind: KIND });
            }
            b'a'..=b'z' | b'0'..=b'9' => true,
            b'-' => !previous_was_hyphen,
            _ => false,
        };
        if !allowed {
            return Err(IdentifierError::InvalidCharacter { kind: KIND, offset });
        }
        previous_was_hyphen = byte == b'-';
    }

    if previous_was_hyphen {
        return Err(IdentifierError::InvalidBoundary { kind: KIND });
    }
    Ok(())
}

fn validate_track(value: &str) -> Result<(), IdentifierError> {
    const KIND: IdentifierKind = IdentifierKind::Track;
    validate_length(KIND, value, TrackId::MAX_LEN)?;

    if let Some((offset, _)) = value.char_indices().find(|(_, c)| c.is_control()) {
        return Err(IdentifierError::InvalidCharacter { kind: KIND, offset });
    }
    if value.starts_with(char::is_whitespace) || value.ends_with(char::is_whitespace) {
        return Err(IdentifierError::InvalidBoundary { kind: KIND });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// Independent oracle for the provider grammar, written without sharing
    /// code with the validator under test.
    fn is_valid_provider(s: &str) -> bool {
        let chars_ok = s
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        let starts_ok = s.chars().next().is_some_and(|c| c.is_ascii_lowercase());
        (1..=ProviderId::MAX_LEN).contains(&s.len())
            && chars_ok
            && starts_ok
            && !s.ends_with('-')
            && !s.contains("--")
    }

    #[test]
    fn provider_accepts_known_providers() {
        for value in ["mock", "local", "spotify", "a", "lrc-file", "v2-api"] {
            let id = ProviderId::new(value).unwrap();
            assert_eq!(id.as_str(), value);
            assert_eq!(id.to_string(), value);
            assert_eq!(value.parse::<ProviderId>().unwrap(), id);
            assert_eq!(ProviderId::try_from(value.to_owned()).unwrap(), id);
        }
    }

    #[test]
    fn provider_accepts_maximum_length() {
        let value = "a".repeat(ProviderId::MAX_LEN);
        assert!(ProviderId::new(&value).is_ok());
    }

    #[test]
    fn provider_rejects_invalid_values_with_specific_errors() {
        use IdentifierError::{Empty, InvalidBoundary, InvalidCharacter, TooLong};
        let kind = IdentifierKind::Provider;
        let too_long = "a".repeat(ProviderId::MAX_LEN + 1);
        let cases: [(&str, IdentifierError); 10] = [
            ("", Empty { kind }),
            (
                &too_long,
                TooLong {
                    kind,
                    len: 33,
                    max: 32,
                },
            ),
            ("Spotify", InvalidCharacter { kind, offset: 0 }),
            ("spoTify", InvalidCharacter { kind, offset: 3 }),
            ("1abc", InvalidBoundary { kind }),
            ("-abc", InvalidBoundary { kind }),
            ("abc-", InvalidBoundary { kind }),
            ("a--b", InvalidCharacter { kind, offset: 2 }),
            ("a_b", InvalidCharacter { kind, offset: 1 }),
            ("caf\u{e9}", InvalidCharacter { kind, offset: 3 }),
        ];
        for (value, expected) in cases {
            assert_eq!(ProviderId::new(value), Err(expected), "input: {value:?}");
            assert!(ProviderId::try_from(value.to_owned()).is_err());
        }
    }

    #[test]
    fn track_accepts_opaque_values() {
        for value in [
            "4uLU6hMCjMI75M1A2tKUQC",
            "local:sha256:ab12",
            "曲 名",
            "أغنية",
        ] {
            let id = TrackId::new(value).unwrap();
            assert_eq!(id.as_str(), value);
            assert_eq!(id.as_ref(), value);
            assert_eq!(id.to_string(), value);
            assert_eq!(value.parse::<TrackId>().unwrap(), id);
            assert_eq!(TrackId::try_from(value.to_owned()).unwrap(), id);
        }
    }

    #[test]
    fn track_rejects_invalid_values_with_specific_errors() {
        use IdentifierError::{Empty, InvalidBoundary, InvalidCharacter, TooLong};
        let kind = IdentifierKind::Track;
        let too_long = "x".repeat(TrackId::MAX_LEN + 1);
        let cases: [(&str, IdentifierError); 7] = [
            ("", Empty { kind }),
            (
                &too_long,
                TooLong {
                    kind,
                    len: 257,
                    max: 256,
                },
            ),
            ("a\nb", InvalidCharacter { kind, offset: 1 }),
            ("\u{0}", InvalidCharacter { kind, offset: 0 }),
            ("曲\u{7f}", InvalidCharacter { kind, offset: 3 }),
            (" a", InvalidBoundary { kind }),
            ("a\u{3000}", InvalidBoundary { kind }),
        ];
        for (value, expected) in cases {
            assert_eq!(TrackId::new(value), Err(expected), "input: {value:?}");
            assert!(TrackId::try_from(value.to_owned()).is_err());
        }
    }

    #[test]
    fn errors_never_echo_the_rejected_value() {
        let secret = "Private Listening Session";
        let err = ProviderId::new(secret).unwrap_err();
        assert!(!err.to_string().contains(secret));

        let secret_track = format!(" {secret}");
        let err = TrackId::new(&secret_track).unwrap_err();
        assert!(!err.to_string().contains(secret));
        assert_eq!(
            err.to_string(),
            "track id starts or ends with a disallowed character"
        );
    }

    proptest! {
        #[test]
        fn provider_validator_matches_oracle(value in "\\PC{0,40}|[a-z0-9-]{0,40}") {
            prop_assert_eq!(ProviderId::new(&value).is_ok(), is_valid_provider(&value));
        }

        #[test]
        fn provider_grammar_values_round_trip(value in "[a-z](-?[a-z0-9]){0,15}") {
            let id = ProviderId::new(&value).unwrap();
            prop_assert_eq!(id.as_str(), value.as_str());
        }

        #[test]
        fn track_without_control_or_edge_whitespace_round_trips(
            value in "[^\\p{Cc}\\s]([^\\p{Cc}]{0,40}[^\\p{Cc}\\s])?"
        ) {
            prop_assume!(value.len() <= TrackId::MAX_LEN);
            let id = TrackId::new(&value).unwrap();
            prop_assert_eq!(id.as_str(), value.as_str());
        }

        #[test]
        fn track_with_control_character_is_rejected(
            prefix in "[a-z]{0,8}",
            control in "\\p{Cc}",
            suffix in "[a-z]{0,8}",
        ) {
            let value = format!("{prefix}{control}{suffix}");
            let is_invalid_character = matches!(
                TrackId::new(&value),
                Err(IdentifierError::InvalidCharacter { offset, .. }) if offset == prefix.len()
            );
            prop_assert!(is_invalid_character);
        }
    }
}

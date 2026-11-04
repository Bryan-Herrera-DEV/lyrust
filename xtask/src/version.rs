//! Minimal version-string helpers for tool diagnostics.

/// Finds the first `MAJOR.MINOR.PATCH` token in a tool's `--version` output.
/// A leading `v` is ignored.
pub(crate) fn find_version(text: &str) -> Option<&str> {
    text.split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | ',' | '@'))
        .map(|token| token.strip_prefix('v').unwrap_or(token))
        .find(|token| is_version_core(token))
}

/// Returns the major component of a `MAJOR.MINOR.PATCH` version.
pub(crate) fn major(version: &str) -> Option<&str> {
    version.split('.').next().filter(|part| !part.is_empty())
}

fn is_version_core(token: &str) -> bool {
    let mut parts = 0;
    for part in token.split('.') {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        parts += 1;
    }
    parts == 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_versions_in_real_tool_output() {
        let cases = [
            ("rustc 1.100.1 (20ddd0171 2026-11-25)", "1.100.1"),
            ("v24.16.0", "24.16.0"),
            ("11.29.0\n", "11.29.0"),
            ("just 1.59.0", "1.59.0"),
            ("cargo-nextest 0.9.152 (b44b7adf7 2026-11-13)", "0.9.152"),
            ("gitleaks version v8.30.1", "8.30.1"),
            ("pnpm@11.29.0", "11.29.0"),
        ];
        for (output, expected) in cases {
            assert_eq!(find_version(output), Some(expected), "output: {output:?}");
        }
    }

    #[test]
    fn rejects_text_without_a_full_version() {
        for output in ["", "unknown", "1.2", "1.2.x", "1..2", "2026-11-25"] {
            assert_eq!(find_version(output), None, "output: {output:?}");
        }
    }

    #[test]
    fn extracts_major_component() {
        assert_eq!(major("24.23.0"), Some("24"));
        assert_eq!(major(""), None);
    }
}

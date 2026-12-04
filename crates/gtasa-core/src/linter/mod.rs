//! Token scanner and strict linter for GTA San Andreas `~...~` formatting tags.

mod rules;
mod tokens;

pub use rules::lint_entry;
pub use tokens::{classify_tag, parse_tokens, Token, TokenKind};

use serde::{Deserialize, Serialize};

/// Severity of a lint diagnostic on a GXT entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LintSeverity {
    Error,
    Warning,
}

/// Diagnostic produced by validating a GXT text entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LintIssue {
    pub severity: LintSeverity,
    pub code: String,
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gxt::GxtDocument;
    use std::path::PathBuf;

    #[test]
    fn parses_adjacent_keybind_and_nav_tags_cleanly() {
        let s = "Press ~k~~PED_ANSWER_PHONE~ or ~u~~d~~<~~>~ Move";
        let issues = lint_entry(s, Some(s));
        assert!(issues.is_empty(), "unexpected issues: {issues:?}");
    }

    #[test]
    fn catches_unclosed_tilde_and_missing_placeholder() {
        let issues = lint_entry("You won $~1!", Some("You won $~1~! (~a~)"));
        assert!(issues.iter().any(|i| i.code == "unclosed_tilde"));
        assert!(issues.iter().any(|i| i.code == "placeholder_mismatch"));
    }

    #[test]
    fn american_gxt_has_zero_fatal_lint_errors() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../text/american.gxt");
        if !path.exists() {
            return;
        }
        let doc = GxtDocument::from_file(path).expect("load american.gxt");
        let mut errors = Vec::new();
        for table in &doc.tables {
            for entry in &table.entries {
                for issue in lint_entry(&entry.text, None) {
                    if issue.severity == LintSeverity::Error {
                        errors.push((table.name.clone(), entry.crc32, issue));
                    }
                }
            }
        }
        assert!(errors.is_empty(), "fatal lint errors in american.gxt: {errors:?}");
    }
}

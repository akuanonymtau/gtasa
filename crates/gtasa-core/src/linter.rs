//! Token scanner and strict linter for GTA San Andreas `~...~` formatting tags.

use crate::charset::encode_gtasa;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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

/// Semantic category of a parsed `~...~` formatting token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TokenKind {
    Color,
    SubtitlePrefix,
    Newline,
    Placeholder,
    KeybindPrefix,
    ActionOrButton,
    IconOrNav,
    UnknownTag,
}

/// A parsed segment inside a GTA SA GXT string (either plain text or a `~...~` token).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token<'a> {
    Text(&'a str),
    Tag { raw: &'a str, inner: &'a str, kind: TokenKind },
    UnclosedTilde(&'a str),
}

/// Scan a GTA SA string into text segments and `~...~` tokens without breaking
/// adjacent tags such as `~k~~PED_ANSWER_PHONE~` or `~u~~d~~<~~>~`.
pub fn parse_tokens(input: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0;
    let mut text_start = 0;

    while i < bytes.len() {
        if bytes[i] == b'~' {
            if i > text_start {
                tokens.push(Token::Text(&input[text_start..i]));
            }
            if let Some(rel_end) = input[i + 1..].find('~') {
                let end = i + 1 + rel_end;
                let inner = &input[i + 1..end];
                let raw = &input[i..=end];
                tokens.push(Token::Tag {
                    raw,
                    inner,
                    kind: classify_tag(inner),
                });
                i = end + 1;
                text_start = i;
            } else {
                tokens.push(Token::UnclosedTilde(&input[i..]));
                return tokens;
            }
        } else {
            i += 1;
        }
    }

    if text_start < bytes.len() {
        tokens.push(Token::Text(&input[text_start..]));
    }
    tokens
}

/// Classify the inner content of a `~...~` tag based on observed GTA SA tokens.
pub fn classify_tag(inner: &str) -> TokenKind {
    match inner {
        "r" | "g" | "b" | "w" | "y" | "s" | "h" | "p" | "l" => TokenKind::Color,
        "z" => TokenKind::SubtitlePrefix,
        "n" => TokenKind::Newline,
        "1" | "a" => TokenKind::Placeholder,
        "k" => TokenKind::KeybindPrefix,
        "u" | "d" | "<" | ">" => TokenKind::IconOrNav,
        "A" | "C" | "J" | "K" | "M" | "N" | "S" | "T" | "V" | "W" | "X" | "Y" | "o" | "t"
        | "x" => TokenKind::ActionOrButton,
        _ if !inner.is_empty()
            && inner
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') =>
        {
            TokenKind::ActionOrButton
        }
        _ => TokenKind::UnknownTag,
    }
}

/// Validate a GXT string for charset compatibility, tag integrity, optional
/// placeholder preservation against a reference string, and line length.
pub fn lint_entry(text: &str, reference: Option<&str>) -> Vec<LintIssue> {
    let mut issues = Vec::new();

    if let Err(err) = encode_gtasa(text) {
        issues.push(LintIssue {
            severity: LintSeverity::Error,
            code: "invalid_charset".to_string(),
            message: err.to_string(),
        });
    }

    let tokens = parse_tokens(text);
    for tok in &tokens {
        match tok {
            Token::UnclosedTilde(rest) => {
                issues.push(LintIssue {
                    severity: LintSeverity::Error,
                    code: "unclosed_tilde".to_string(),
                    message: format!("Unclosed '~' token starting at: {rest}"),
                });
            }
            Token::Tag { raw, inner, kind } => {
                if inner.is_empty() {
                    issues.push(LintIssue {
                        severity: LintSeverity::Error,
                        code: "empty_tag".to_string(),
                        message: "Empty '~~' tag found".to_string(),
                    });
                } else if *kind == TokenKind::UnknownTag {
                    issues.push(LintIssue {
                        severity: LintSeverity::Warning,
                        code: "unknown_tag".to_string(),
                        message: format!("Unrecognized GTA SA formatting tag: {raw}"),
                    });
                }
            }
            Token::Text(_) => {}
        }
    }

    if let Some(ref_text) = reference {
        let ref_counts = count_preserved_tokens(ref_text);
        let cur_counts = count_preserved_tokens(text);
        for (tag, ref_count) in &ref_counts {
            let cur_count = cur_counts.get(tag).copied().unwrap_or(0);
            if cur_count != *ref_count {
                issues.push(LintIssue {
                    severity: LintSeverity::Error,
                    code: "placeholder_mismatch".to_string(),
                    message: format!(
                        "Required token '{tag}' count mismatch (expected {ref_count}, found {cur_count})"
                    ),
                });
            }
        }
    }

    // Warn on very long lines without ~n~ that may overflow HUD/subtitle margins.
    let visible_len: usize = tokens
        .iter()
        .map(|t| match t {
            Token::Text(s) => s.chars().count(),
            Token::Tag { kind: TokenKind::Newline, .. } => 0,
            Token::Tag { kind: TokenKind::Placeholder, .. } => 4,
            _ => 0,
        })
        .sum();
    if visible_len > 180 && !text.contains("~n~") {
        issues.push(LintIssue {
            severity: LintSeverity::Warning,
            code: "long_unbroken_line".to_string(),
            message: format!(
                "Long text ({visible_len} visible chars) without '~n~' line break"
            ),
        });
    }

    issues
}

fn count_preserved_tokens(text: &str) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for tok in parse_tokens(text) {
        if let Token::Tag { raw, kind, .. } = tok {
            if matches!(
                kind,
                TokenKind::Placeholder | TokenKind::KeybindPrefix | TokenKind::ActionOrButton
            ) {
                *counts.entry(raw.to_string()).or_insert(0) += 1;
            }
        }
    }
    counts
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

//! Lint validation rules for GXT text entries.

use super::tokens::{parse_tokens, Token, TokenKind};
use super::{LintIssue, LintSeverity};
use crate::charset::encode_gtasa;
use std::collections::HashMap;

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

    let visible_len: usize = tokens
        .iter()
        .map(|t| match t {
            Token::Text(s) => s.chars().count(),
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

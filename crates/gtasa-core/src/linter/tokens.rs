//! Tokenizer for GTA San Andreas `~...~` formatting tags.

use serde::{Deserialize, Serialize};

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

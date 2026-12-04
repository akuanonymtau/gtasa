//! Smart heuristic to distinguish human-translatable GXT text from pure tags or code IDs.

use gtasa_core::{parse_tokens, Token};

/// Returns `true` if `text` contains human-translatable words rather than
/// only `~...~` tags, numbers, symbols, or internal `CODE_ID` tokens.
pub fn is_translatable_entry(text: &str) -> bool {
    let mut plain = String::new();
    for tok in parse_tokens(text) {
        if let Token::Text(s) = tok {
            if !plain.is_empty() && !plain.ends_with(' ') && !s.starts_with(' ') {
                plain.push(' ');
            }
            plain.push_str(s);
        }
    }

    let trimmed = plain.trim();
    if trimmed.is_empty() {
        return false;
    }

    // Must contain at least one alphabetic letter (skips `~z~4`, `~1~ / ~1~`, `---`).
    if !trimmed.chars().any(|c| c.is_alphabetic()) {
        return false;
    }

    // Skip single-token internal identifiers like `STEAL_4`, `SYND_4C`, `FET_LG`, `DUMMY`.
    let is_single_token = !trimmed.chars().any(char::is_whitespace);
    if is_single_token {
        if trimmed.contains('_') {
            return false;
        }
        let all_upper_or_digit = trimmed
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-');
        if all_upper_or_digit && trimmed.chars().any(|c| c.is_ascii_digit()) {
            return false;
        }
        if matches!(trimmed, "DUMMY" | "NULL" | "NONE") {
            return false;
        }
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_translatable_text_from_tags_and_code_ids() {
        assert!(is_translatable_entry("Stats"));
        assert!(is_translatable_entry("Property for sale"));
        assert!(is_translatable_entry("~z~No more bets."));
        assert!(is_translatable_entry(
            "Press ~k~~VEHICLE_HANDBRAKE~ to stop."
        ));

        assert!(!is_translatable_entry("~z~4"));
        assert!(!is_translatable_entry("~1~"));
        assert!(!is_translatable_entry("~u~~d~~<~~>~"));
        assert!(!is_translatable_entry("STEAL_4"));
        assert!(!is_translatable_entry("SYND_4C"));
        assert!(!is_translatable_entry("DUMMY"));
        assert!(!is_translatable_entry("   "));
    }
}

//! Deterministic GTA SA `~...~` tag masking and unmasking for Machine Translation SDKs.
//!
//! Unlike LLMs, traditional MT engines do not understand `~...~` tokens (`~n~`, `~z~`,
//! `~k~~VEHICLE_HANDBRAKE~`, `~1~`). This module extracts every tag before sending text
//! to an MT SDK, replaces it with a structured placeholder, and strictly verifies that
//! all tags survive intact after translation.

use gtasa_core::{parse_tokens, Token};
use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaskedGxtText {
    pub masked: String,
    pub tags: Vec<String>,
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn unescape_xml(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&gt;", ">")
        .replace("&lt;", "<")
        .replace("&amp;", "&")
}

/// Mask all `~...~` tags as `<x id="N"/>` XML elements and escape plain text for XML/HTML MT modes.
pub fn mask_gtasa_tags_xml(text: &str) -> MaskedGxtText {
    let mut masked = String::with_capacity(text.len() + 16);
    let mut tags = Vec::new();

    for tok in parse_tokens(text) {
        match tok {
            Token::Text(s) => masked.push_str(&escape_xml(s)),
            Token::Tag { raw, .. } => {
                let id = tags.len();
                tags.push(raw.to_string());
                masked.push_str(&format!("<x id=\"{id}\"/>"));
            }
            Token::UnclosedTilde(rest) => masked.push_str(&escape_xml(rest)),
        }
    }

    MaskedGxtText { masked, tags }
}

/// Unmask `<x id="N"/>` placeholders back into exact `~...~` tags and verify 1:1 tag parity.
pub fn unmask_gtasa_tags_xml(translated: &str, tags: &[String]) -> Result<String, String> {
    static RE_XML: OnceLock<Regex> = OnceLock::new();
    let re = RE_XML.get_or_init(|| {
        Regex::new(r#"<x\s+id\s*=\s*["'](\d+)["']\s*/?\s*>"#).expect("valid xml tag regex")
    });

    restore_placeholders(translated, tags, re, true)
}

/// Mask all `~...~` tags as `[[G0]]` tokens for plain-text MT engines (e.g., AWS Translate).
pub fn mask_gtasa_tags_plain(text: &str) -> MaskedGxtText {
    let mut masked = String::with_capacity(text.len() + 16);
    let mut tags = Vec::new();

    for tok in parse_tokens(text) {
        match tok {
            Token::Text(s) => masked.push_str(s),
            Token::Tag { raw, .. } => {
                let id = tags.len();
                tags.push(raw.to_string());
                masked.push_str(&format!("[[G{id}]]"));
            }
            Token::UnclosedTilde(rest) => masked.push_str(rest),
        }
    }

    MaskedGxtText { masked, tags }
}

/// Unmask `[[G0]]` tokens back into exact `~...~` tags and verify 1:1 tag parity.
pub fn unmask_gtasa_tags_plain(translated: &str, tags: &[String]) -> Result<String, String> {
    static RE_PLAIN: OnceLock<Regex> = OnceLock::new();
    let re = RE_PLAIN
        .get_or_init(|| Regex::new(r"\[\[\s*G(\d+)\s*\]\]").expect("valid plain tag regex"));

    restore_placeholders(translated, tags, re, false)
}

fn restore_placeholders(
    translated: &str,
    tags: &[String],
    re: &Regex,
    xml_unescape: bool,
) -> Result<String, String> {
    let mut seen_counts = vec![0usize; tags.len()];
    let mut out = String::with_capacity(translated.len());
    let mut last_end = 0;

    for caps in re.captures_iter(translated) {
        let m = caps.get(0).expect("full match");
        let seg = &translated[last_end..m.start()];
        out.push_str(&if xml_unescape {
            unescape_xml(seg)
        } else {
            seg.to_string()
        });

        let id: usize = caps[1]
            .parse()
            .map_err(|_| format!("invalid tag placeholder id '{}'", &caps[1]))?;
        let raw_tag = tags
            .get(id)
            .ok_or_else(|| format!("unknown tag placeholder id={id} (expected < {})", tags.len()))?;
        seen_counts[id] += 1;
        out.push_str(raw_tag);
        last_end = m.end();
    }

    let tail = &translated[last_end..];
    out.push_str(&if xml_unescape {
        unescape_xml(tail)
    } else {
        tail.to_string()
    });

    for (id, &count) in seen_counts.iter().enumerate() {
        if count != 1 {
            return Err(format!(
                "MT engine altered tag '{}' (placeholder id={id} appeared {count} time(s))",
                tags[id]
            ));
        }
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_mask_and_unmask_preserves_adjacent_and_newline_tags() {
        let src = "~z~Press ~k~~VEHICLE_HANDBRAKE~ to stop & drift.~n~Score: ~1~";
        let masked = mask_gtasa_tags_xml(src);
        assert_eq!(
            masked.tags,
            vec!["~z~", "~k~", "~VEHICLE_HANDBRAKE~", "~n~", "~1~"]
        );
        assert_eq!(
            masked.masked,
            "<x id=\"0\"/>Press <x id=\"1\"/><x id=\"2\"/> to stop &amp; drift.<x id=\"3\"/>Score: <x id=\"4\"/>"
        );

        let mt_out = "<x id=\"0\"/>Tekan <x id=\"1\"/><x id=\"2\"/> untuk berhenti &amp; nge-drift.<x id=\"3\"/>Skor: <x id=\"4\"/>";
        let restored = unmask_gtasa_tags_xml(mt_out, &masked.tags).unwrap();
        assert_eq!(
            restored,
            "~z~Tekan ~k~~VEHICLE_HANDBRAKE~ untuk berhenti & nge-drift.~n~Skor: ~1~"
        );
    }

    #[test]
    fn plain_mask_and_unmask_preserves_tags() {
        let src = "~r~Mission Failed!~w~ Try again.";
        let masked = mask_gtasa_tags_plain(src);
        assert_eq!(masked.masked, "[[G0]]Mission Failed![[G1]] Try again.");

        let restored =
            unmask_gtasa_tags_plain("[[G0]]Misi Gagal![[G1]] Coba lagi.", &masked.tags).unwrap();
        assert_eq!(restored, "~r~Misi Gagal!~w~ Coba lagi.");
    }

    #[test]
    fn rejects_dropped_or_duplicated_tags() {
        let masked = mask_gtasa_tags_xml("~z~Watch out ~1~!");
        let missing = unmask_gtasa_tags_xml("<x id=\"0\"/>Awas!", &masked.tags);
        assert!(missing.is_err());

        let duplicated =
            unmask_gtasa_tags_xml("<x id=\"0\"/>Awas <x id=\"1\"/><x id=\"1\"/>!", &masked.tags);
        assert!(duplicated.is_err());
    }
}

//! Syntax highlighting for GTA San Andreas `~...~` tokens inside the text inspector.

use crate::theme::token_highlight_color;
use egui::text::LayoutJob;
use egui::{Color32, FontFamily, FontId, TextFormat};
use gtasa_core::{parse_tokens, Token};

/// Build a syntax-highlighted `LayoutJob` for inspecting `~...~` tags cleanly.
pub fn build_highlighted_job(text: &str, dark: bool) -> LayoutJob {
    let mut job = LayoutJob::default();
    let base_color = if dark {
        Color32::from_rgb(228, 232, 240)
    } else {
        Color32::from_rgb(30, 35, 44)
    };
    let tag_bg = if dark {
        Color32::from_rgb(38, 43, 54)
    } else {
        Color32::from_rgb(232, 236, 244)
    };

    for tok in parse_tokens(text) {
        match tok {
            Token::Text(s) => {
                job.append(
                    s,
                    0.0,
                    TextFormat {
                        font_id: FontId::new(13.5, FontFamily::Proportional),
                        color: base_color,
                        ..Default::default()
                    },
                );
            }
            Token::Tag { raw, inner, kind } => {
                job.append(
                    raw,
                    0.0,
                    TextFormat {
                        font_id: FontId::new(12.5, FontFamily::Monospace),
                        color: token_highlight_color(inner, kind, dark),
                        background: tag_bg,
                        ..Default::default()
                    },
                );
            }
            Token::UnclosedTilde(rest) => {
                job.append(
                    rest,
                    0.0,
                    TextFormat {
                        font_id: FontId::new(13.5, FontFamily::Monospace),
                        color: Color32::WHITE,
                        background: Color32::from_rgb(198, 40, 40),
                        ..Default::default()
                    },
                );
            }
        }
    }
    job
}

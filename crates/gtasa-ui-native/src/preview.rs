//! Tag syntax highlighting and live GTA San Andreas HUD/Subtitle preview widget.

use crate::theme::{gtasa_color_for_code, token_highlight_color};
use egui::text::LayoutJob;
use egui::{Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Stroke, TextFormat, Ui};
use gtasa_core::{parse_tokens, Token, TokenKind};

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

/// Render a lightweight 16:9 GTA San Andreas viewport mockup showing how the
/// subtitle or HUD help box will appear in-game.
pub fn render_gtasa_hud_preview(ui: &mut Ui, text: &str) {
    let is_subtitle = text.trim_start().starts_with("~z~");
    let mode_label = if is_subtitle {
        "Preview: Bottom Subtitle (~z~)"
    } else {
        "Preview: HUD / Help Box"
    };
    ui.label(egui::RichText::new(mode_label).small().weak());

    let desired_width = ui.available_width().max(220.0);
    let desired_height = (desired_width * 9.0 / 16.0).clamp(135.0, 190.0);
    let (rect, _resp) =
        ui.allocate_exact_size(egui::vec2(desired_width, desired_height), egui::Sense::hover());

    let painter = ui.painter_at(rect);

    // Simulated dark night Los Santos backdrop.
    painter.rect_filled(rect, CornerRadius::same(6), Color32::from_rgb(18, 22, 28));
    painter.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, Color32::from_rgb(52, 58, 72)),
        egui::StrokeKind::Inside,
    );

    // Subtle horizon band for visual depth.
    let horizon = Rect::from_min_max(
        Pos2::new(rect.left(), rect.center().y + 10.0),
        Pos2::new(rect.right(), rect.bottom()),
    );
    painter.rect_filled(horizon, CornerRadius::ZERO, Color32::from_rgb(13, 16, 21));

    let job = build_in_game_layout_job(text);
    let max_wrap = (rect.width() - if is_subtitle { 28.0 } else { 44.0 }).max(120.0);
    let mut job_with_wrap = job;
    job_with_wrap.wrap.max_width = max_wrap;

    let galley = painter.layout_job(job_with_wrap);

    if is_subtitle {
        let text_size = galley.size();
        let x = rect.center().x - text_size.x / 2.0;
        let y = (rect.bottom() - text_size.y - 14.0).max(rect.top() + 8.0);
        // Subtle drop shadow for subtitle legibility.
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(x - 6.0, y - 3.0),
                egui::vec2(text_size.x + 12.0, text_size.y + 6.0),
            ),
            CornerRadius::same(3),
            Color32::from_black_alpha(150),
        );
        painter.galley(Pos2::new(x, y), galley, Color32::WHITE);
    } else {
        // Top-left translucent GTA SA help/mission box.
        let box_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 12.0, rect.top() + 12.0),
            egui::vec2(
                (galley.size().x + 16.0).min(rect.width() - 24.0),
                (galley.size().y + 12.0).min(rect.height() - 24.0),
            ),
        );
        painter.rect_filled(box_rect, CornerRadius::same(3), Color32::from_black_alpha(205));
        painter.galley(
            Pos2::new(box_rect.left() + 8.0, box_rect.top() + 6.0),
            galley,
            Color32::WHITE,
        );
    }

    // Corner resolution badge.
    painter.text(
        Pos2::new(rect.right() - 8.0, rect.top() + 6.0),
        Align2::RIGHT_TOP,
        "16:9 HUD",
        FontId::new(10.0, FontFamily::Monospace),
        Color32::from_rgb(110, 120, 140),
    );
}

fn build_in_game_layout_job(text: &str) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut current_color = Color32::from_rgb(240, 240, 240);
    let font = FontId::new(13.0, FontFamily::Proportional);

    let tokens = parse_tokens(text);
    let mut iter = tokens.into_iter().peekable();
    while let Some(tok) = iter.next() {
        match tok {
            Token::Text(s) => {
                job.append(
                    s,
                    0.0,
                    TextFormat {
                        font_id: font.clone(),
                        color: current_color,
                        ..Default::default()
                    },
                );
            }
            Token::Tag { raw, inner, kind } => match kind {
                TokenKind::Color => {
                    if let Some(c) = gtasa_color_for_code(inner) {
                        current_color = c;
                    }
                }
                TokenKind::SubtitlePrefix => {}
                TokenKind::Newline => {
                    job.append(
                        "\n",
                        0.0,
                        TextFormat {
                            font_id: font.clone(),
                            color: current_color,
                            ..Default::default()
                        },
                    );
                }
                TokenKind::Placeholder => {
                    let mock = if inner == "1" { "100" } else { "TXT" };
                    job.append(
                        mock,
                        0.0,
                        TextFormat {
                            font_id: font.clone(),
                            color: current_color,
                            ..Default::default()
                        },
                    );
                }
                TokenKind::KeybindPrefix => {
                    if let Some(Token::Tag { inner: action, .. }) = iter.peek() {
                        let label = format!("[{}]", action);
                        iter.next();
                        job.append(
                            &label,
                            0.0,
                            TextFormat {
                                font_id: FontId::new(11.5, FontFamily::Monospace),
                                color: Color32::from_rgb(255, 220, 110),
                                ..Default::default()
                            },
                        );
                    }
                }
                TokenKind::ActionOrButton | TokenKind::IconOrNav => {
                    let label = format!("[{}]", inner);
                    job.append(
                        &label,
                        0.0,
                        TextFormat {
                            font_id: FontId::new(11.5, FontFamily::Monospace),
                            color: Color32::from_rgb(130, 210, 240),
                            ..Default::default()
                        },
                    );
                }
                TokenKind::UnknownTag => {
                    job.append(
                        raw,
                        0.0,
                        TextFormat {
                            font_id: font.clone(),
                            color: Color32::from_rgb(239, 83, 80),
                            ..Default::default()
                        },
                    );
                }
            },
            Token::UnclosedTilde(rest) => {
                job.append(
                    rest,
                    0.0,
                    TextFormat {
                        font_id: font.clone(),
                        color: Color32::from_rgb(239, 83, 80),
                        ..Default::default()
                    },
                );
            }
        }
    }
    job
}

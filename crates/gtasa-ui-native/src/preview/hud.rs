//! Live 16:9 GTA San Andreas subtitle / HUD help box mockup renderer.

use crate::theme::gtasa_color_for_code;
use egui::text::LayoutJob;
use egui::{Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Stroke, TextFormat, Ui};
use gtasa_core::{parse_tokens, Token, TokenKind};

pub fn render_gtasa_hud_preview(ui: &mut Ui, text: &str) {
    let is_subtitle = text.trim_start().starts_with("~z~");
    let mode_label = if is_subtitle {
        "Preview: Bottom Subtitle (~z~)"
    } else {
        "Preview: HUD / Help Box"
    };
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(mode_label).small().weak());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new("16:9 HUD")
                    .monospace()
                    .small()
                    .color(Color32::from_rgb(110, 120, 140)),
            );
        });
    });

    let desired_width = ui.available_width().max(220.0);
    let desired_height = (desired_width * 9.0 / 16.0).clamp(130.0, 185.0);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(desired_width, desired_height), egui::Sense::hover());

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(6), Color32::from_rgb(18, 22, 28));
    painter.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, Color32::from_rgb(52, 58, 72)),
        egui::StrokeKind::Inside,
    );

    let horizon = Rect::from_min_max(
        Pos2::new(rect.left(), rect.center().y + 10.0),
        Pos2::new(rect.right(), rect.bottom()),
    );
    painter.rect_filled(horizon, CornerRadius::ZERO, Color32::from_rgb(13, 16, 21));

    let mut job = build_in_game_layout_job(text);
    job.wrap.max_width = (rect.width() - if is_subtitle { 28.0 } else { 40.0 }).max(120.0);
    let galley = painter.layout_job(job);

    if is_subtitle {
        let text_size = galley.size();
        let x = rect.center().x - text_size.x / 2.0;
        let y = (rect.bottom() - text_size.y - 14.0).max(rect.top() + 8.0);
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
}

fn build_in_game_layout_job(text: &str) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut current_color = Color32::from_rgb(240, 240, 240);
    let font = FontId::new(13.0, FontFamily::Proportional);

    let tokens = parse_tokens(text);
    let mut iter = tokens.into_iter().peekable();
    while let Some(tok) = iter.next() {
        match tok {
            Token::Text(s) => job.append(s, 0.0, fmt(font.clone(), current_color)),
            Token::Tag { raw, inner, kind } => match kind {
                TokenKind::Color => {
                    if let Some(c) = gtasa_color_for_code(inner) {
                        current_color = c;
                    }
                }
                TokenKind::SubtitlePrefix => {}
                TokenKind::Newline => job.append("\n", 0.0, fmt(font.clone(), current_color)),
                TokenKind::Placeholder => {
                    let mock = if inner == "1" { "100" } else { "TXT" };
                    job.append(mock, 0.0, fmt(font.clone(), current_color));
                }
                TokenKind::KeybindPrefix => {
                    if let Some(Token::Tag { inner: action, .. }) = iter.peek() {
                        let label = format!("[{action}]");
                        iter.next();
                        job.append(
                            &label,
                            0.0,
                            fmt(
                                FontId::new(11.5, FontFamily::Monospace),
                                Color32::from_rgb(255, 220, 110),
                            ),
                        );
                    }
                }
                TokenKind::ActionOrButton | TokenKind::IconOrNav => {
                    job.append(
                        &format!("[{inner}]"),
                        0.0,
                        fmt(
                            FontId::new(11.5, FontFamily::Monospace),
                            Color32::from_rgb(130, 210, 240),
                        ),
                    );
                }
                TokenKind::UnknownTag => {
                    job.append(raw, 0.0, fmt(font.clone(), Color32::from_rgb(239, 83, 80)));
                }
            },
            Token::UnclosedTilde(rest) => {
                job.append(rest, 0.0, fmt(font.clone(), Color32::from_rgb(239, 83, 80)));
            }
        }
    }
    job
}

fn fmt(font_id: FontId, color: Color32) -> TextFormat {
    TextFormat {
        font_id,
        color,
        ..Default::default()
    }
}

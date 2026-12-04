//! Clean visual styling and GTA San Andreas tag color palette for `gtasa-editor`.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Margin, Stroke, Style, Visuals};
use gtasa_core::TokenKind;
use std::sync::Arc;

/// Embed Instrument Sans, Instrument Serif (display), and JetBrains Mono (code/hashes/tags).
pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        "instrument_sans".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../assets/fonts/InstrumentSans-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "instrument_serif".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../assets/fonts/InstrumentSerif-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "jetbrains_mono".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../assets/fonts/JetBrainsMono-Regular.ttf"
        ))),
    );

    if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
        prop.insert(0, "instrument_sans".to_owned());
        prop.push("jetbrains_mono".to_owned());
    }
    if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
        mono.insert(0, "jetbrains_mono".to_owned());
    }
    fonts.families.insert(
        FontFamily::Name("display".into()),
        vec![
            "instrument_serif".to_owned(),
            "instrument_sans".to_owned(),
        ],
    );

    ctx.set_fonts(fonts);
}

/// Color tokens used across the editor and live HUD preview.
pub struct Palette {
    pub accent: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub err: Color32,
    pub ai: Color32,
    pub modified: Color32,
    pub muted: Color32,
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            accent: Color32::from_rgb(232, 168, 56),
            ok: Color32::from_rgb(102, 187, 106),
            warn: Color32::from_rgb(255, 202, 40),
            err: Color32::from_rgb(239, 83, 80),
            ai: Color32::from_rgb(126, 87, 194),
            modified: Color32::from_rgb(66, 165, 245),
            muted: Color32::from_rgb(142, 150, 165),
        }
    } else {
        Palette {
            accent: Color32::from_rgb(198, 128, 18),
            ok: Color32::from_rgb(46, 125, 50),
            warn: Color32::from_rgb(230, 145, 0),
            err: Color32::from_rgb(198, 40, 40),
            ai: Color32::from_rgb(94, 53, 177),
            modified: Color32::from_rgb(25, 118, 210),
            muted: Color32::from_rgb(105, 113, 128),
        }
    }
}

/// Apply calm, tidy spacing and surface colors without IDE clutter.
pub fn apply_theme(ctx: &egui::Context, dark: bool) {
    let mut style: Style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.window_margin = Margin::same(10);
    style.spacing.indent = 14.0;

    let mut visuals = if dark {
        let mut v = Visuals::dark();
        v.panel_fill = Color32::from_rgb(22, 25, 32);
        v.window_fill = Color32::from_rgb(26, 30, 38);
        v.faint_bg_color = Color32::from_rgb(28, 32, 41);
        v.extreme_bg_color = Color32::from_rgb(15, 17, 22);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(44, 49, 61));
        v.widgets.inactive.bg_fill = Color32::from_rgb(34, 39, 49);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(54, 61, 76));
        v.widgets.hovered.bg_fill = Color32::from_rgb(45, 52, 66);
        v.widgets.active.bg_fill = Color32::from_rgb(56, 65, 82);
        v.selection.bg_fill = Color32::from_rgb(52, 78, 118);
        v
    } else {
        let mut v = Visuals::light();
        v.panel_fill = Color32::from_rgb(245, 246, 249);
        v.window_fill = Color32::from_rgb(255, 255, 255);
        v.faint_bg_color = Color32::from_rgb(238, 240, 245);
        v.extreme_bg_color = Color32::from_rgb(255, 255, 255);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(218, 222, 230));
        v
    };

    let rounding = CornerRadius::same(4);
    visuals.widgets.noninteractive.corner_radius = rounding;
    visuals.widgets.inactive.corner_radius = rounding;
    visuals.widgets.hovered.corner_radius = rounding;
    visuals.widgets.active.corner_radius = rounding;

    style.visuals = visuals;
    ctx.set_style(style);
}

/// Map a GTA SA `~...~` color code (`r`, `g`, `b`, `y`, etc.) to its HUD display color.
pub fn gtasa_color_for_code(inner: &str) -> Option<Color32> {
    match inner {
        "r" => Some(Color32::from_rgb(235, 76, 76)),
        "g" => Some(Color32::from_rgb(102, 204, 102)),
        "b" => Some(Color32::from_rgb(90, 165, 245)),
        "y" => Some(Color32::from_rgb(255, 220, 75)),
        "w" | "s" => Some(Color32::from_rgb(240, 240, 240)),
        "h" => Some(Color32::from_rgb(255, 255, 255)),
        "p" => Some(Color32::from_rgb(190, 110, 235)),
        "l" => Some(Color32::from_rgb(135, 135, 135)),
        _ => None,
    }
}

/// Syntax-highlight color for `~...~` tokens inside the text inspector.
pub fn token_highlight_color(inner: &str, kind: TokenKind, dark: bool) -> Color32 {
    if let Some(c) = gtasa_color_for_code(inner) {
        if !dark && inner == "w" {
            return Color32::from_rgb(80, 90, 105);
        }
        return c;
    }
    match kind {
        TokenKind::SubtitlePrefix => Color32::from_rgb(100, 181, 246),
        TokenKind::Newline => Color32::from_rgb(171, 130, 255),
        TokenKind::Placeholder => Color32::from_rgb(255, 167, 38),
        TokenKind::KeybindPrefix | TokenKind::ActionOrButton | TokenKind::IconOrNav => {
            Color32::from_rgb(77, 208, 225)
        }
        TokenKind::UnknownTag => Color32::from_rgb(239, 83, 80),
        TokenKind::Color => Color32::from_rgb(220, 220, 220),
    }
}

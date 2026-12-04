//! Tag syntax highlighting and live GTA San Andreas HUD/Subtitle preview widget.

mod highlight;
mod hud;

pub use highlight::build_highlighted_job;
pub use hud::render_gtasa_hud_preview;

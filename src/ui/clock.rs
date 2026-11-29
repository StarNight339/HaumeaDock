//! Clock with fixed-width digits, repainted once per minute (plan.md §6.12).

use std::time::Duration;

use chrono::{Local, Timelike};
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Ui};

use super::theme;

fn font() -> FontId {
    FontId::proportional(theme::CLOCK_FONT_SIZE)
}

/// Width of one character cell: digits use the widest digit, so `11:11` and
/// `00:00` take the same space (tabular figures).
fn cell_width(ui: &Ui, c: char) -> f32 {
    let measure = |c: char| ui.ctx().fonts_mut(|f| f.glyph_width(&font(), c));
    if c.is_ascii_digit() {
        ('0'..='9').map(measure).fold(0.0, f32::max)
    } else {
        measure(c)
    }
}

pub fn text_width(ui: &Ui, text: &str) -> f32 {
    text.chars().map(|c| cell_width(ui, c)).sum()
}

/// Slot width for the clock, including its padding.
pub fn slot_width(ui: &Ui, format: &str) -> f32 {
    // Measure a sample with every digit at its widest so the width never changes.
    let sample = Local::now().format(format).to_string();
    text_width(ui, &sample) + 2.0 * theme::CLOCK_PAD_X
}

pub fn current_text(format: &str) -> String {
    Local::now().format(format).to_string()
}

/// Draws `text` centred in `rect` with each character in a fixed cell.
pub fn paint(ui: &Ui, rect: Rect, text: &str) {
    let painter = ui.painter();
    let mut x = rect.center().x - text_width(ui, text) / 2.0;
    for c in text.chars() {
        let w = cell_width(ui, c);
        let center = Pos2::new(x + w / 2.0, rect.center().y);
        painter.text(center, Align2::CENTER_CENTER, c, font(), theme::TEXT);
        x += w;
    }
}

/// Asks egui to repaint right after the next minute starts.
pub fn schedule_repaint(ctx: &egui::Context) {
    let now = Local::now();
    let secs = 60 - u64::from(now.second());
    let millis = 1000 - u64::from(now.nanosecond() / 1_000_000).min(999);
    ctx.request_repaint_after(Duration::from_secs(secs - 1) + Duration::from_millis(millis));
}

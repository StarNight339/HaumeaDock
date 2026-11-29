//! App-name tooltip above a hovered button.
//!
//! It lives in its own small OS window (an egui viewport) because the dock's
//! window region is clipped to the capsule, so anything drawn above the dock
//! inside the dock window would be cut off (plan.md §6.11).

use eframe::egui::{
    self, Align2, CornerRadius, FontId, Pos2, Stroke, StrokeKind, ViewportBuilder, ViewportId,
    pos2, vec2,
};

use super::theme;

fn font() -> FontId {
    FontId::proportional(theme::TOOLTIP_FONT_SIZE)
}

/// Shows `text` centred above `anchor` (screen points: button centre-x, top-y).
pub fn show(ctx: &egui::Context, text: &str, anchor: Pos2) {
    let text_size = ctx
        .fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font(), theme::TEXT))
        .size();
    let size = text_size + 2.0 * vec2(theme::TOOLTIP_PAD_X, theme::TOOLTIP_PAD_Y);
    let pos = pos2(
        (anchor.x - size.x / 2.0).round(),
        (anchor.y - theme::TOOLTIP_GAP - size.y).round(),
    );

    let builder = ViewportBuilder::default()
        .with_title("HaumeaDock tooltip")
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_taskbar(false)
        .with_always_on_top()
        .with_active(false)
        .with_mouse_passthrough(true)
        .with_inner_size(size)
        .with_position(pos);

    let text = text.to_owned();
    ctx.show_viewport_immediate(
        ViewportId::from_hash_of("haumea-tooltip"),
        builder,
        |ui, _| {
            let rect = egui::Rect::from_min_size(ui.max_rect().min, size);
            let painter = ui.painter();
            painter.rect(
                rect.shrink(0.5),
                CornerRadius::same(theme::TOOLTIP_RADIUS),
                theme::TOOLTIP_BG,
                Stroke::new(1.0, theme::TOOLTIP_BORDER),
                StrokeKind::Inside,
            );
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                &text,
                font(),
                theme::TEXT,
            );
        },
    );
}

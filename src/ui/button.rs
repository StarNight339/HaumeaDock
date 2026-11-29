//! Icon button: background (hover/active), icon, status dot.

use eframe::egui::{
    Align2, Color32, CornerRadius, FontId, Id, Rect, Response, TextureHandle, Ui, pos2, vec2,
};

use super::theme;
use crate::core::model::DockItem;

/// Paints one dock button into `rect`. `response` is the button's interaction.
pub fn paint(
    ui: &Ui,
    rect: Rect,
    response: &Response,
    item: &DockItem,
    icon: Option<&TextureHandle>,
    accent: Color32,
    id: Id,
) {
    let ctx = ui.ctx();
    let painter = ui.painter();

    // Background: dock colour → hover colour, then → active colour.
    let hover_t =
        ctx.animate_bool_with_time(id.with("hover"), response.hovered(), theme::HOVER_FADE);
    let active_t = ctx.animate_bool_with_time(id.with("active"), item.is_active, theme::HOVER_FADE);
    let bg = theme::DOCK_BG
        .lerp_to_gamma(theme::BUTTON_HOVER, hover_t)
        .lerp_to_gamma(theme::BUTTON_ACTIVE, active_t);
    if bg != theme::DOCK_BG {
        painter.rect_filled(rect, CornerRadius::same(radius(rect)), bg);
    }

    // Icon: the app's real icon, or its first letter in a circle while loading / if none.
    let icon_rect = Rect::from_center_size(rect.center(), vec2(theme::ICON_SIZE, theme::ICON_SIZE));
    match icon {
        Some(texture) => {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            painter.image(texture.id(), icon_rect, uv, Color32::WHITE);
        }
        None => paint_fallback_icon(ui, icon_rect, &item.name),
    }

    // Status dot: none (pinned only) → grey (running) → accent (active).
    let running = !item.windows.is_empty();
    let running_t = ctx.animate_bool_with_time(id.with("running"), running, theme::DOT_FADE);
    let dot_active_t =
        ctx.animate_bool_with_time(id.with("dot-active"), item.is_active, theme::DOT_FADE);
    if running_t > 0.0 {
        let color = theme::DOT_RUNNING
            .lerp_to_gamma(accent, dot_active_t)
            .gamma_multiply(running_t);
        let r = theme::DOT_SIZE / 2.0;
        let center = pos2(
            rect.center().x,
            rect.bottom() - theme::DOT_BOTTOM_OFFSET - r,
        );
        painter.circle_filled(center, r, color);
    }
}

fn radius(rect: Rect) -> u8 {
    (rect.height() / 2.0).round().clamp(0.0, 255.0) as u8
}

fn paint_fallback_icon(ui: &Ui, rect: Rect, name: &str) {
    let painter = ui.painter();
    painter.circle_filled(rect.center(), rect.width() / 2.0, theme::FALLBACK_ICON_BG);
    let letter = fallback_letter(name);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        letter,
        FontId::proportional(theme::FALLBACK_LETTER_SIZE),
        theme::TEXT,
    );
}

/// First letter for the fallback icon. Skips Thai leading vowels (เ แ โ ใ ไ),
/// which are written before the consonant they belong to, so "ไฟล์" gives "ฟ".
pub fn fallback_letter(name: &str) -> String {
    let is_leading_vowel = |c: char| ('\u{0E40}'..='\u{0E44}').contains(&c);
    name.chars()
        .find(|&c| c.is_alphanumeric() && !is_leading_vowel(c))
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default()
}

/// Vertical separator centred in `rect`.
pub fn paint_separator(ui: &Ui, rect: Rect) {
    let line = Rect::from_center_size(
        rect.center(),
        vec2(theme::SEPARATOR_WIDTH, theme::SEPARATOR_HEIGHT),
    );
    ui.painter()
        .rect_filled(line, CornerRadius::ZERO, theme::SEPARATOR);
}

#[cfg(test)]
mod tests {
    use super::fallback_letter;

    #[test]
    fn fallback_letters() {
        assert_eq!(fallback_letter("chrome"), "C");
        assert_eq!(fallback_letter("ไฟล์"), "ฟ");
        assert_eq!(fallback_letter("เครื่องคิดเลข"), "ค");
        assert_eq!(fallback_letter("  7-Zip"), "7");
        assert_eq!(fallback_letter(""), "");
    }
}

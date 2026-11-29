//! All design values (colours, sizes, animation times) live here — plan.md §2.
//! Drawing code must not contain literal colours or sizes.

use eframe::egui::Color32;

use crate::core::layout::Metrics;

// Colours
pub const DOCK_BG: Color32 = Color32::from_rgb(0x17, 0x17, 0x1a);
pub const BUTTON_HOVER: Color32 = Color32::from_rgb(0x23, 0x23, 0x27);
pub const BUTTON_ACTIVE: Color32 = Color32::from_rgb(0x2a, 0x2a, 0x2f);
/// Default accent; becomes configurable in phase 5.
pub const ACCENT: Color32 = Color32::from_rgb(0xf5, 0xb5, 0x4a);
pub const DOT_RUNNING: Color32 = Color32::from_rgb(0x78, 0x71, 0x6c);
pub const SEPARATOR: Color32 = Color32::from_rgb(0x3f, 0x3f, 0x46);
pub const TEXT: Color32 = Color32::from_rgb(0xe7, 0xe5, 0xe4);
/// Background of the letter-in-circle fallback icon.
pub const FALLBACK_ICON_BG: Color32 = Color32::from_rgb(0x3f, 0x3f, 0x46);

// Sizes (logical points)
pub const PAD_X: f32 = 8.0;
pub const PAD_Y: f32 = 6.0;
pub const BUTTON_GAP: f32 = 4.0;
pub const BUTTON_SIZE: f32 = 46.0;
pub const ICON_SIZE: f32 = 28.0;
pub const DOT_SIZE: f32 = 4.0;
/// Distance from the button's bottom edge to the dot's bottom edge.
pub const DOT_BOTTOM_OFFSET: f32 = 3.0;
pub const SEPARATOR_WIDTH: f32 = 1.0;
pub const SEPARATOR_HEIGHT: f32 = 24.0;
pub const SEPARATOR_MARGIN: f32 = 8.0;
pub const CLOCK_FONT_SIZE: f32 = 14.0;
/// Horizontal padding inside the clock slot.
pub const CLOCK_PAD_X: f32 = 6.0;
pub const FALLBACK_LETTER_SIZE: f32 = 14.0;
pub const BOTTOM_MARGIN: f32 = 12.0;

// Animation (seconds)
pub const HOVER_FADE: f32 = 0.12;
pub const DOT_FADE: f32 = 0.15;

pub const METRICS: Metrics = Metrics {
    button: BUTTON_SIZE,
    gap: BUTTON_GAP,
    pad_x: PAD_X,
    pad_y: PAD_Y,
    separator: SEPARATOR_WIDTH,
    separator_margin: SEPARATOR_MARGIN,
};

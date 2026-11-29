//! Loads the embedded fonts into egui: Inter for Latin, Noto Sans Thai as fallback.

use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};

const INTER: &[u8] = include_bytes!("../../assets/fonts/Inter-SemiBold.ttf");
const NOTO_THAI: &[u8] = include_bytes!("../../assets/fonts/NotoSansThai-Regular.ttf");

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts
        .font_data
        .insert("inter".into(), Arc::new(FontData::from_static(INTER)));
    fonts.font_data.insert(
        "noto-thai".into(),
        Arc::new(FontData::from_static(NOTO_THAI)),
    );

    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        let list = fonts.families.entry(family).or_default();
        list.insert(0, "noto-thai".into());
        list.insert(0, "inter".into());
    }
    ctx.set_fonts(fonts);
}

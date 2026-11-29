//! `DockApp`: owns all runtime state and implements [`eframe::App`].

use eframe::egui;

use crate::cli::Cli;
use crate::platform::Platform;
use crate::ui::theme;

pub struct DockApp {
    platform: Box<dyn Platform>,
    #[allow(dead_code)] // used by the debug panel / config loading in later phases
    cli: Cli,
}

impl DockApp {
    pub fn new(platform: Box<dyn Platform>, cli: Cli) -> Self {
        log::info!(
            "dock created; platform reports {} windows",
            platform.list_windows().len()
        );
        Self { platform, cli }
    }

    pub fn platform(&self) -> &dyn Platform {
        self.platform.as_ref()
    }
}

impl eframe::App for DockApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Phase 0 placeholder: an empty capsule so the window is visible.
        let rect = ui.max_rect();
        let radius = rect.height() / 2.0;
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(radius as u8), theme::DOCK_BG);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }
}

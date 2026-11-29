//! `DockApp`: owns all runtime state and implements [`eframe::App`].

use eframe::egui::{self, ViewportCommand, pos2, vec2};

use crate::cli::Cli;
use crate::core::model::{AppKey, DockItem, PinnedApp};
use crate::core::{filter, reconcile};
use crate::platform::{Platform, fake};
use crate::ui::dock::{self, DockAction};
use crate::ui::{clock, fonts, theme};

/// Until config exists (phase 5).
const CLOCK_FORMAT: &str = "%H:%M";

pub struct DockApp {
    platform: Box<dyn Platform>,
    #[allow(dead_code)] // used by the debug panel / config loading in later phases
    cli: Cli,
    pinned: Vec<PinnedApp>,
    items: Vec<DockItem>,
    /// Last size/position sent to the window, to avoid re-sending every frame.
    placed: Option<(egui::Vec2, egui::Pos2)>,
}

impl DockApp {
    pub fn new(cc: &eframe::CreationContext<'_>, platform: Box<dyn Platform>, cli: Cli) -> Self {
        fonts::install(&cc.egui_ctx);
        let mut app = Self {
            platform,
            cli,
            pinned: fake::sample_pinned(),
            items: Vec::new(),
            placed: None,
        };
        app.refresh();
        log::info!("dock created with {} items", app.items.len());
        app
    }

    pub fn platform(&self) -> &dyn Platform {
        self.platform.as_ref()
    }

    /// Re-enumerates windows and rebuilds dock items.
    fn refresh(&mut self) {
        let windows = filter::visible_windows(&self.platform.list_windows(), None);
        let prev: Vec<AppKey> = self.items.iter().map(|i| i.key.clone()).collect();
        self.items = reconcile::reconcile(
            &self.pinned,
            &windows,
            self.platform.foreground_window(),
            &prev,
        );
    }

    /// Phase 1 placeholder: activate the front window, or launch if not running.
    /// Phase 4 replaces this with `core::command`.
    fn on_click(&mut self, index: usize) {
        let Some(item) = self.items.get(index) else {
            return;
        };
        let result = match (item.windows.first(), &item.key) {
            (Some(&id), _) => self.platform.activate(id),
            (None, AppKey::Exe(path)) => self.platform.launch(path),
            (None, _) => return,
        };
        if let Err(e) = result {
            log::warn!("click on {} failed: {e}", item.name);
        }
        self.refresh();
    }

    /// Resizes and moves the window to fit the dock, only when the values change.
    fn place_window(&mut self, ctx: &egui::Context, size: (f32, f32)) {
        let scale = ctx.pixels_per_point();
        let (x, y) = crate::core::layout::dock_position(
            self.platform.work_area(),
            scale,
            size,
            theme::BOTTOM_MARGIN,
        );
        let target = (vec2(size.0, size.1), pos2(x, y));
        if self.placed != Some(target) {
            log::debug!(
                "placing dock: size {:?} at {:?} (scale {scale})",
                target.0,
                target.1
            );
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(target.0));
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(target.1));
            self.placed = Some(target);
        }
    }
}

impl eframe::App for DockApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        let clock_text = clock::current_text(CLOCK_FORMAT);
        let clock_width = clock::slot_width(ui, CLOCK_FORMAT);
        let elements = dock::elements(&self.items, true);
        let size = theme::METRICS.dock_size(&dock::slots(&elements, clock_width));
        self.place_window(&ctx, size);

        if let Some(DockAction::Clicked(i)) =
            dock::show(ui, &self.items, &elements, clock_width, &clock_text)
        {
            self.on_click(i);
        }

        clock::schedule_repaint(&ctx);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }
}

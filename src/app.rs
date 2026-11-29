//! `DockApp`: owns all runtime state and implements [`eframe::App`].

use std::time::{Duration, Instant};

use eframe::egui::{self, ViewportCommand, pos2, vec2};

use crate::cli::Cli;
use crate::core::model::{AppKey, DockItem, PinnedApp};
use crate::core::{filter, reconcile};
use crate::platform::{Platform, fake};
use crate::ui::dock::{self, DockAction};
use crate::ui::icons::IconCache;
use crate::ui::{clock, fonts, theme};

/// Until config exists (phase 5).
const CLOCK_FORMAT: &str = "%H:%M";
/// Window list polling (phase 2: 1 s; phase 4 adds WinEvent hooks and slows this to 2 s).
const POLL_INTERVAL: Duration = Duration::from_secs(1);

pub struct DockApp {
    platform: Box<dyn Platform>,
    #[allow(dead_code)] // used by the debug panel / config loading in later phases
    cli: Cli,
    pinned: Vec<PinnedApp>,
    items: Vec<DockItem>,
    /// Last size/position sent to the window, to avoid re-sending every frame.
    placed: Option<(egui::Vec2, egui::Pos2)>,
    last_refresh: Instant,
    icons: IconCache,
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
            last_refresh: Instant::now(),
            icons: IconCache::new(&cc.egui_ctx),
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
        let started = Instant::now();
        let windows = filter::visible_windows(&self.platform.list_windows(), std::process::id());
        let prev: Vec<AppKey> = self.items.iter().map(|i| i.key.clone()).collect();
        self.items = reconcile::reconcile(
            &self.pinned,
            &windows,
            self.platform.foreground_window(),
            &prev,
        );
        self.last_refresh = Instant::now();

        let keys: Vec<&AppKey> = self.items.iter().map(|i| &i.key).collect();
        if keys != prev.iter().collect::<Vec<_>>() {
            let names: Vec<&str> = self.items.iter().map(|i| i.name.as_str()).collect();
            log::info!("dock items: {names:?}");
        }
        log::trace!("refresh took {:?}", started.elapsed());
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

        // Temporary polling until WinEvent hooks arrive in phase 4.
        let since = self.last_refresh.elapsed();
        if since >= POLL_INTERVAL {
            self.refresh();
            ctx.request_repaint_after(POLL_INTERVAL);
        } else {
            ctx.request_repaint_after(POLL_INTERVAL - since);
        }

        self.icons.poll(&ctx);
        let icon_px = (theme::ICON_SIZE * ctx.pixels_per_point()).round() as u32;
        self.icons.request_missing(&self.items, icon_px);

        let clock_text = clock::current_text(CLOCK_FORMAT);
        let clock_width = clock::slot_width(ui, CLOCK_FORMAT);
        let elements = dock::elements(&self.items, true);
        let size = theme::METRICS.dock_size(&dock::slots(&elements, clock_width));
        self.place_window(&ctx, size);

        if let Some(DockAction::Clicked(i)) = dock::show(
            ui,
            &self.items,
            &self.icons,
            &elements,
            clock_width,
            &clock_text,
        ) {
            self.on_click(i);
        }

        clock::schedule_repaint(&ctx);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }
}

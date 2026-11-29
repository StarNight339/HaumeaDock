//! `DockApp`: owns all runtime state and implements [`eframe::App`].
//!
//! Frame flow (plan.md §5.3):
//! 1. Drain platform events → mark dirty.
//! 2. Refresh when dirty for ≥ 50 ms (debounce) or every 2 s (safety poll).
//! 3. Draw; clicks become `Command`s executed through the platform.
//! 4. Schedule the next repaint (clock minute, poll, animations).

use std::time::{Duration, Instant};

use eframe::egui::{self, ViewportCommand, pos2, vec2};
use raw_window_handle::HasWindowHandle;

use crate::cli::Cli;
use crate::core::command::{self, Click, Command};
use crate::core::model::{AppKey, DockItem, PinnedApp};
use crate::core::{filter, reconcile};
use crate::platform::{
    DockWindow, EventWatcher, Platform, PlatformEvent, fake, spawn_event_watcher,
};
use crate::ui::context_menu::{self, MenuOutcome, OpenMenu};
use crate::ui::dock::{self, DockAction};
use crate::ui::icons::IconCache;
use crate::ui::{clock, fonts, theme, tooltip};

/// Until config exists (phase 5).
const CLOCK_FORMAT: &str = "%H:%M";
/// Wait this long after the last change event before re-enumerating.
const DEBOUNCE: Duration = Duration::from_millis(50);
/// Safety net in case an event is missed (and the only source without hooks).
const POLL_INTERVAL: Duration = Duration::from_secs(2);

pub struct DockApp {
    platform: Box<dyn Platform>,
    #[allow(dead_code)] // used by the debug panel / config loading in later phases
    cli: Cli,
    pinned: Vec<PinnedApp>,
    items: Vec<DockItem>,
    icons: IconCache,
    events: Option<EventWatcher>,
    window: Option<DockWindow>,
    /// Last size/position sent to the window, to avoid re-sending every frame.
    placed: Option<(egui::Vec2, egui::Pos2)>,
    last_refresh: Instant,
    /// When the first unprocessed change arrived.
    dirty_since: Option<Instant>,
    /// Hidden because a fullscreen app is in front.
    hidden: bool,
    /// Hovered app and since when (tooltip delay).
    hover: Option<(AppKey, Instant)>,
    menu: Option<OpenMenu>,
}

impl DockApp {
    pub fn new(cc: &eframe::CreationContext<'_>, platform: Box<dyn Platform>, cli: Cli) -> Self {
        fonts::install(&cc.egui_ctx);

        let window = cc
            .window_handle()
            .ok()
            .and_then(|h| DockWindow::from_raw(h.as_raw()));
        if window.is_none() {
            log::warn!("no native window handle; dock window styling disabled");
        }

        let repaint_ctx = cc.egui_ctx.clone();
        let events = spawn_event_watcher(Box::new(move || repaint_ctx.request_repaint()));
        if events.is_none() {
            log::info!("no window event hooks; polling every {POLL_INTERVAL:?}");
        }

        let mut app = Self {
            platform,
            cli,
            pinned: fake::sample_pinned(),
            items: Vec::new(),
            icons: IconCache::new(&cc.egui_ctx),
            events,
            window,
            placed: None,
            last_refresh: Instant::now(),
            dirty_since: None,
            hidden: false,
            hover: None,
            menu: None,
        };
        app.refresh();
        log::info!("dock created with {} items", app.items.len());
        app
    }

    pub fn platform(&self) -> &dyn Platform {
        self.platform.as_ref()
    }

    fn mark_dirty(&mut self) {
        self.dirty_since.get_or_insert_with(Instant::now);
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
        self.dirty_since = None;

        let keys: Vec<&AppKey> = self.items.iter().map(|i| &i.key).collect();
        if keys != prev.iter().collect::<Vec<_>>() {
            let names: Vec<&str> = self.items.iter().map(|i| i.name.as_str()).collect();
            log::info!("dock items: {names:?}");
        }
        log::trace!("refresh took {:?}", started.elapsed());

        if let Some(window) = &self.window {
            // winit can reset ex-styles (e.g. after resizes); re-apply if so.
            window.ensure_styles();
        }
        self.update_fullscreen_visibility();
    }

    fn update_fullscreen_visibility(&mut self) {
        let hide = self.platform.is_fullscreen_app_active();
        if hide != self.hidden {
            log::info!(
                "{} dock (fullscreen app)",
                if hide { "hiding" } else { "showing" }
            );
            self.hidden = hide;
            if let Some(window) = &self.window {
                window.set_visible(!hide);
                if !hide {
                    window.keep_on_top();
                }
            }
        }
    }

    /// Step 1–2 of the frame flow. Returns how long until the next forced refresh.
    fn process_events(&mut self) -> Duration {
        let mut foreground_changed = false;
        if let Some(events) = &self.events {
            for ev in events.events.try_iter() {
                if ev == PlatformEvent::Foreground {
                    foreground_changed = true;
                }
                self.dirty_since.get_or_insert_with(Instant::now);
            }
        }
        if foreground_changed && let Some(window) = &self.window {
            // Other topmost windows may have jumped in front of us.
            window.keep_on_top();
        }

        let now = Instant::now();
        let poll_due = self.last_refresh + POLL_INTERVAL;
        let debounce_due = self.dirty_since.map(|t| t + DEBOUNCE);
        let due = debounce_due.map_or(poll_due, |d| d.min(poll_due));
        if now >= due {
            self.refresh();
            POLL_INTERVAL
        } else {
            due - now
        }
    }

    fn on_click(&mut self, index: usize, click: Click) {
        let Some(item) = self.items.get(index) else {
            return;
        };
        let foreground = self.platform.foreground_window();
        if let Some(cmd) = command::on_click(item, click, foreground) {
            log::debug!("{} clicked ({click:?}) → {cmd:?}", item.name);
            self.execute(cmd);
        }
    }

    fn execute(&mut self, cmd: Command) {
        let result = match &cmd {
            Command::Launch(exe) => self.platform.launch(exe),
            Command::Activate(id) => self.platform.activate(*id),
            Command::Minimize(id) => self.platform.minimize(*id),
            Command::Close(id) => self.platform.close(*id),
        };
        if let Err(e) = result {
            log::warn!("{cmd:?} failed: {e}");
        }
        self.mark_dirty();
    }

    /// Tooltip with the app name after hovering a button for `TOOLTIP_DELAY`.
    fn show_tooltip(
        &mut self,
        ctx: &egui::Context,
        hovered: Option<(usize, egui::Rect)>,
        origin: egui::Pos2,
    ) {
        let target = hovered
            .filter(|_| self.menu.is_none())
            .and_then(|(i, rect)| self.items.get(i).map(|item| (item, rect)));
        let Some((item, rect)) = target else {
            self.hover = None;
            return;
        };
        let since = match &self.hover {
            Some((key, t)) if *key == item.key => *t,
            _ => {
                let now = Instant::now();
                self.hover = Some((item.key.clone(), now));
                now
            }
        };
        let delay = Duration::from_secs_f32(theme::TOOLTIP_DELAY);
        let elapsed = since.elapsed();
        if elapsed >= delay {
            tooltip::show(ctx, &item.name, origin + rect.center_top().to_vec2());
        } else {
            ctx.request_repaint_after(delay - elapsed);
        }
    }

    fn show_menu(&mut self, ctx: &egui::Context) {
        let Some(menu) = &mut self.menu else {
            return;
        };
        // The app may have closed while the menu was open.
        if !self.items.iter().any(|i| i.key == menu.key) {
            self.menu = None;
            return;
        }
        match context_menu::show(ctx, menu) {
            MenuOutcome::Open => {}
            MenuOutcome::Closed => self.menu = None,
            MenuOutcome::Chosen(commands) => {
                self.menu = None;
                for cmd in commands {
                    self.execute(cmd);
                }
            }
        }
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
        if self.placed == Some(target) {
            return;
        }
        log::debug!(
            "placing dock: size {:?} at {:?} (scale {scale})",
            target.0,
            target.1
        );
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(target.0));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(target.1));
        if let Some(window) = &self.window {
            window.ensure_styles();
            window.set_capsule_region(
                (size.0 * scale).round() as i32,
                (size.1 * scale).round() as i32,
            );
        }
        self.placed = Some(target);
    }
}

impl eframe::App for DockApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        let next_refresh = self.process_events();
        ctx.request_repaint_after(next_refresh);

        self.icons.poll(&ctx);
        let icon_px = (theme::ICON_SIZE * ctx.pixels_per_point()).round() as u32;
        self.icons.request_missing(&self.items, icon_px);

        let clock_text = clock::current_text(CLOCK_FORMAT);
        let clock_width = clock::slot_width(ui, CLOCK_FORMAT);
        let elements = dock::elements(&self.items, true);
        let size = theme::METRICS.dock_size(&dock::slots(&elements, clock_width));
        self.place_window(&ctx, size);

        let out = dock::show(
            ui,
            &self.items,
            &self.icons,
            &elements,
            clock_width,
            &clock_text,
        );
        // Screen position of the dock window (logical points), for popups.
        let origin = self.placed.map_or(egui::Pos2::ZERO, |(_, pos)| pos);

        match out.action {
            Some(DockAction::Clicked(i, click)) => {
                self.menu = None;
                self.on_click(i, click);
            }
            Some(DockAction::Menu(i, rect)) => {
                if let Some(item) = self.items.get(i) {
                    self.menu = Some(OpenMenu {
                        key: item.key.clone(),
                        title: item.name.clone(),
                        entries: context_menu::entries(item),
                        anchor: origin + rect.center_top().to_vec2(),
                        had_focus: false,
                    });
                }
            }
            None => {}
        }

        self.show_tooltip(&ctx, out.hovered, origin);
        self.show_menu(&ctx);

        clock::schedule_repaint(&ctx);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }
}

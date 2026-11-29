//! `DockApp`: owns all runtime state and implements [`eframe::App`].
//!
//! Frame flow (plan.md §5.3):
//! 1. Drain platform/tray events → mark dirty.
//! 2. Refresh when dirty for ≥ 50 ms (debounce) or every 2 s (safety poll, which
//!    also checks `config.toml` for edits).
//! 3. Draw; clicks become `Command`s executed through the platform.
//! 4. Schedule the next repaint (clock minute, poll, animations).

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{self, Color32, ViewportCommand, pos2, vec2};
use raw_window_handle::HasWindowHandle;

use crate::cli::Cli;
use crate::core::command::{self, Click, Command};
use crate::core::config::{self, Config, LoadOutcome};
use crate::core::model::{AppKey, DockItem, PinnedApp};
use crate::core::{filter, reconcile};
use crate::platform::{
    DockWindow, EventWatcher, Platform, PlatformEvent, fake, spawn_event_watcher,
};
#[cfg(windows)]
use crate::tray::{Tray, TrayAction};
use crate::ui::context_menu::{self, MenuAction, MenuOutcome, OpenMenu};
use crate::ui::dock::{self, DockAction};
use crate::ui::icons::IconCache;
use crate::ui::{clock, fonts, theme, tooltip};

/// Wait this long after the last change event before re-enumerating.
const DEBOUNCE: Duration = Duration::from_millis(50);
/// Safety net in case an event is missed (and the only source without hooks).
const POLL_INTERVAL: Duration = Duration::from_secs(2);

pub struct DockApp {
    platform: Box<dyn Platform>,
    #[allow(dead_code)] // used by the debug panel in a later phase
    cli: Cli,
    config: Config,
    /// `None` when there's no config directory (then settings aren't persisted).
    config_path: Option<PathBuf>,
    config_mtime: Option<SystemTime>,
    items: Vec<DockItem>,
    icons: IconCache,
    events: Option<EventWatcher>,
    window: Option<DockWindow>,
    #[cfg(windows)]
    tray: Option<Tray>,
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
    first_frame_done: bool,
}

/// Loads (or creates) the config, logging what happened.
fn load_config(path: Option<&PathBuf>, fake: bool) -> Config {
    let Some(path) = path else {
        log::warn!("no config directory; using defaults (changes won't be saved)");
        return if fake {
            Config {
                pinned: fake::sample_pinned(),
                ..Config::default()
            }
        } else {
            Config::default()
        };
    };
    match config::load_or_create(path) {
        Ok(LoadOutcome::Loaded { config, warnings }) => {
            log::info!("config loaded from {}", path.display());
            for w in warnings {
                log::warn!("config: {w}");
            }
            config
        }
        Ok(LoadOutcome::Created(config)) => {
            log::info!("created default config at {}", path.display());
            config
        }
        Ok(LoadOutcome::Recovered {
            config,
            broken,
            error,
        }) => {
            log::error!(
                "config did not parse ({error}); kept it as {} and started with defaults",
                broken.display()
            );
            config
        }
        Err(e) => {
            log::error!("config: {e}; using defaults");
            Config::default()
        }
    }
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

        let config_path = cli.config.clone().or_else(config::default_path);
        let config = load_config(config_path.as_ref(), cli.fake);
        let config_mtime = config_path.as_deref().and_then(config::modified);

        #[cfg(windows)]
        let tray = {
            let repaint_ctx = cc.egui_ctx.clone();
            Tray::new(
                platform.autostart_enabled(),
                config.accent_rgb(),
                move || repaint_ctx.request_repaint(),
            )
        };

        let mut app = Self {
            platform,
            cli,
            config,
            config_path,
            config_mtime,
            items: Vec::new(),
            icons: IconCache::new(&cc.egui_ctx),
            events,
            window,
            #[cfg(windows)]
            tray,
            placed: None,
            last_refresh: Instant::now(),
            dirty_since: None,
            hidden: false,
            hover: None,
            menu: None,
            first_frame_done: false,
        };
        app.sync_autostart();
        app.refresh();
        log::info!(
            "dock created with {} items ({} ms after start)",
            app.items.len(),
            crate::logging::since_start().as_millis()
        );
        app
    }

    pub fn platform(&self) -> &dyn Platform {
        self.platform.as_ref()
    }

    fn accent(&self) -> Color32 {
        let [r, g, b] = self.config.accent_rgb();
        Color32::from_rgb(r, g, b)
    }

    fn mark_dirty(&mut self) {
        self.dirty_since.get_or_insert_with(Instant::now);
    }

    // ----- config -----------------------------------------------------------

    fn save_config(&mut self) {
        let Some(path) = &self.config_path else {
            return;
        };
        match config::save(path, &self.config) {
            Ok(()) => {
                // Our own write must not count as an external edit.
                self.config_mtime = config::modified(path);
                log::debug!("config saved");
            }
            Err(e) => log::error!("saving config failed: {e}"),
        }
    }

    fn reload_config(&mut self) {
        let config = load_config(self.config_path.as_ref(), self.cli.fake);
        self.config_mtime = self.config_path.as_deref().and_then(config::modified);
        if config != self.config {
            self.config = config;
            self.sync_autostart();
            self.placed = None; // margin may have changed
            self.mark_dirty();
        }
    }

    /// Hot reload: picks up edits made in a text editor.
    fn check_config_changed(&mut self) {
        let Some(path) = &self.config_path else {
            return;
        };
        let mtime = config::modified(path);
        if mtime.is_some() && mtime != self.config_mtime {
            log::info!("config changed on disk; reloading");
            self.reload_config();
        }
    }

    /// Makes the OS autostart entry match `start_with_windows`.
    fn sync_autostart(&mut self) {
        let want = self.config.start_with_windows;
        if self.platform.autostart_enabled() != want
            && let Err(e) = self.platform.set_autostart(want)
        {
            log::warn!("could not change start-with-Windows: {e}");
        }
        #[cfg(windows)]
        if let Some(tray) = &self.tray {
            tray.set_autostart_checked(self.platform.autostart_enabled());
        }
    }

    fn set_pinned(&mut self, key: &AppKey, pin: bool) {
        let position = self
            .config
            .pinned
            .iter()
            .position(|p| p.key().as_ref() == Some(key));
        match (pin, position) {
            (true, None) => {
                let name = self
                    .items
                    .iter()
                    .find(|i| &i.key == key)
                    .map(|i| i.name.clone());
                let entry = match key {
                    AppKey::Exe(path) => PinnedApp::exe(path.clone()),
                    // Store apps: keep the name, or a non-running pin would show its id.
                    AppKey::Aumid(id) => PinnedApp::store(id.clone(), name),
                    AppKey::Unknown(_) => return,
                };
                self.config.pinned.push(entry);
            }
            (false, Some(i)) => {
                self.config.pinned.remove(i);
            }
            _ => return,
        }
        self.save_config();
        self.refresh();
    }

    /// Live reordering while a pinned button is dragged; saved when the drag ends.
    fn drag_pinned(&mut self, index: usize, pointer_x: f32, rects: &[(usize, egui::Rect)]) {
        let Some(key) = self.items.get(index).map(|i| i.key.clone()) else {
            return;
        };
        let Some(from) = self
            .config
            .pinned
            .iter()
            .position(|p| p.key().as_ref() == Some(&key))
        else {
            return;
        };
        // Target slot = how many *other* pinned buttons sit left of the pointer.
        let to = rects
            .iter()
            .filter(|(i, _)| *i != index && self.items.get(*i).is_some_and(|it| it.pinned))
            .filter(|(_, r)| r.center().x < pointer_x)
            .count()
            .min(self.config.pinned.len() - 1);
        if to != from {
            let entry = self.config.pinned.remove(from);
            self.config.pinned.insert(to, entry);
            self.refresh();
        }
    }

    // ----- windows & refresh -------------------------------------------------

    /// Re-enumerates windows and rebuilds dock items.
    fn refresh(&mut self) {
        let started = Instant::now();
        let windows = filter::visible_windows(&self.platform.list_windows(), std::process::id());
        let prev: Vec<AppKey> = self.items.iter().map(|i| i.key.clone()).collect();
        self.items = reconcile::reconcile(
            &self.config.pinned,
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
        let hide = self.config.hide_on_fullscreen && self.platform.is_fullscreen_app_active();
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

    /// Steps 1–2 of the frame flow. Returns how long until the next forced refresh.
    fn process_events(&mut self, ctx: &egui::Context) -> Duration {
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

        #[cfg(windows)]
        self.process_tray(ctx);
        #[cfg(not(windows))]
        let _ = ctx;

        let now = Instant::now();
        let poll_due = self.last_refresh + POLL_INTERVAL;
        let debounce_due = self.dirty_since.map(|t| t + DEBOUNCE);
        let due = debounce_due.map_or(poll_due, |d| d.min(poll_due));
        if now >= due {
            if now >= poll_due {
                self.check_config_changed();
            }
            self.refresh();
            POLL_INTERVAL
        } else {
            due - now
        }
    }

    #[cfg(windows)]
    fn process_tray(&mut self, ctx: &egui::Context) {
        let actions = self.tray.as_ref().map(Tray::actions).unwrap_or_default();
        for action in actions {
            log::debug!("tray: {action:?}");
            match action {
                TrayAction::OpenConfig => {
                    if let Some(path) = self.config_path.clone()
                        && let Err(e) = self.platform.launch(&path)
                    {
                        log::warn!("opening {} failed: {e}", path.display());
                    }
                }
                TrayAction::ReloadConfig => self.reload_config(),
                TrayAction::ToggleAutostart => {
                    self.config.start_with_windows = !self.platform.autostart_enabled();
                    self.save_config();
                    self.sync_autostart();
                }
                TrayAction::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }
    }

    // ----- input -------------------------------------------------------------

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
            Command::LaunchStore(id) => self.platform.launch_store(id),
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
        let key = menu.key.clone();
        match context_menu::show(ctx, menu) {
            MenuOutcome::Open => {}
            MenuOutcome::Closed => self.menu = None,
            MenuOutcome::Chosen(action) => {
                self.menu = None;
                match action {
                    MenuAction::Run(commands) => {
                        for cmd in commands {
                            self.execute(cmd);
                        }
                    }
                    MenuAction::Pin => self.set_pinned(&key, true),
                    MenuAction::Unpin => self.set_pinned(&key, false),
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
            self.config.bottom_margin as f32,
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
        if !self.first_frame_done {
            self.first_frame_done = true;
            log::info!(
                "first frame {} ms after start",
                crate::logging::since_start().as_millis()
            );
        }

        let next_refresh = self.process_events(&ctx);
        ctx.request_repaint_after(next_refresh);

        self.icons.poll(&ctx);
        let icon_px = (theme::ICON_SIZE * ctx.pixels_per_point()).round() as u32;
        self.icons.request_missing(&self.items, icon_px);

        let clock_format = self.config.clock_format.clone();
        let clock_text = clock::current_text(&clock_format);
        let clock_width = clock::slot_width(ui, &clock_format);
        let elements = dock::elements(&self.items, self.config.show_clock);
        let size = theme::METRICS.dock_size(&dock::slots(&elements, clock_width));
        self.place_window(&ctx, size);

        let out = dock::show(
            ui,
            &self.items,
            &self.icons,
            &elements,
            clock_width,
            &clock_text,
            self.accent(),
        );
        // Screen position of the dock window (logical points), for popups.
        let origin = self.placed.map_or(egui::Pos2::ZERO, |(_, pos)| pos);

        if let Some((i, x)) = out.dragging {
            self.menu = None;
            self.drag_pinned(i, x, &out.rects);
        }
        if out.drag_stopped {
            self.save_config();
        }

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

        if out.dragging.is_none() {
            self.show_tooltip(&ctx, out.hovered, origin);
        }
        self.show_menu(&ctx);

        if self.config.show_clock {
            clock::schedule_repaint(&ctx);
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }
}

//! Tray icon and menu (plan.md §6.14).
//!
//! Created on the main thread (inside eframe's creation closure) and kept alive in
//! `DockApp` — dropping `TrayIcon` removes the icon. `tray-icon` re-adds the icon
//! itself when Explorer restarts (`TaskbarCreated`).

use std::sync::Arc;

use crossbeam_channel::{Receiver, unbounded};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    OpenConfig,
    ReloadConfig,
    ToggleAutostart,
    Quit,
}

pub struct Tray {
    _icon: TrayIcon,
    autostart: CheckMenuItem,
    actions: Receiver<TrayAction>,
}

const ICON_SIZE: u32 = 32;

impl Tray {
    /// `repaint` wakes the UI so menu clicks are handled immediately.
    pub fn new(
        autostart_on: bool,
        accent: [u8; 3],
        repaint: impl Fn() + Send + Sync + 'static,
    ) -> Option<Self> {
        let open = MenuItem::new("เปิดไฟล์ตั้งค่า", true, None);
        let reload = MenuItem::new("โหลดการตั้งค่าใหม่", true, None);
        let autostart = CheckMenuItem::new("เปิดพร้อม Windows", true, autostart_on, None);
        let about = MenuItem::new(
            format!("HaumeaDock {}", env!("CARGO_PKG_VERSION")),
            false,
            None,
        );
        let quit = MenuItem::new("ออก", true, None);

        let menu = Menu::new();
        let appended = menu
            .append(&open)
            .and_then(|()| menu.append(&reload))
            .and_then(|()| menu.append(&autostart))
            .and_then(|()| menu.append(&PredefinedMenuItem::separator()))
            .and_then(|()| menu.append(&about))
            .and_then(|()| menu.append(&quit));
        if let Err(e) = appended {
            log::warn!("building tray menu failed: {e}");
            return None;
        }

        let ids: Vec<(MenuId, TrayAction)> = vec![
            (open.id().clone(), TrayAction::OpenConfig),
            (reload.id().clone(), TrayAction::ReloadConfig),
            (autostart.id().clone(), TrayAction::ToggleAutostart),
            (quit.id().clone(), TrayAction::Quit),
        ];
        let (tx, rx) = unbounded();
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            if let Some((_, action)) = ids.iter().find(|(id, _)| *id == event.id) {
                let _ = tx.send(*action);
                repaint();
            }
        })));

        let icon = match Icon::from_rgba(
            crate::icon_art::render(ICON_SIZE, accent),
            ICON_SIZE,
            ICON_SIZE,
        ) {
            Ok(icon) => icon,
            Err(e) => {
                log::warn!("tray icon image rejected: {e}");
                return None;
            }
        };
        match TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("HaumeaDock")
            .with_icon(icon)
            .build()
        {
            Ok(tray) => Some(Self {
                _icon: tray,
                autostart,
                actions: rx,
            }),
            Err(e) => {
                log::warn!("creating tray icon failed: {e}");
                None
            }
        }
    }

    pub fn actions(&self) -> Vec<TrayAction> {
        self.actions.try_iter().collect()
    }

    pub fn set_autostart_checked(&self, on: bool) {
        self.autostart.set_checked(on);
    }
}

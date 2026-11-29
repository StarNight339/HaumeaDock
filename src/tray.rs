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

/// Draws the tray icon: the dark capsule with three dots, the middle one in the accent colour.
fn icon_rgba(accent: [u8; 3]) -> Vec<u8> {
    let s = ICON_SIZE as f32;
    let (cy, half_h) = (s / 2.0, 7.0);
    let (left, right) = (2.0 + half_h, s - 2.0 - half_h);
    let dots = [
        (s / 2.0 - 8.0, false),
        (s / 2.0, true),
        (s / 2.0 + 8.0, false),
    ];
    let mut px = vec![0u8; (ICON_SIZE * ICON_SIZE * 4) as usize];
    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // Signed distance to the capsule (negative inside).
            let nearest_x = fx.clamp(left, right);
            let d = ((fx - nearest_x).powi(2) + (fy - cy).powi(2)).sqrt() - half_h;
            let coverage = (0.5 - d).clamp(0.0, 1.0);
            if coverage == 0.0 {
                continue;
            }
            let mut rgb = [0x17u8, 0x17, 0x1a];
            for &(dx, is_accent) in &dots {
                let dd = ((fx - dx).powi(2) + (fy - cy).powi(2)).sqrt() - 2.5;
                let t = (0.5 - dd).clamp(0.0, 1.0);
                let dot = if is_accent {
                    accent
                } else {
                    [0x78, 0x71, 0x6c]
                };
                for c in 0..3 {
                    rgb[c] = (f32::from(rgb[c]) * (1.0 - t) + f32::from(dot[c]) * t) as u8;
                }
            }
            let i = ((y * ICON_SIZE + x) * 4) as usize;
            px[i..i + 3].copy_from_slice(&rgb);
            px[i + 3] = (coverage * 255.0) as u8;
        }
    }
    px
}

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

        let icon = match Icon::from_rgba(icon_rgba(accent), ICON_SIZE, ICON_SIZE) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_has_opaque_middle_and_transparent_corners() {
        let px = icon_rgba([0xf5, 0xb5, 0x4a]);
        let alpha = |x: u32, y: u32| px[((y * ICON_SIZE + x) * 4 + 3) as usize];
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(16, 16), 255);
        // Centre pixel is the accent dot.
        let c = ((16 * ICON_SIZE + 16) * 4) as usize;
        assert_eq!(&px[c..c + 3], &[0xf5, 0xb5, 0x4a]);
    }
}

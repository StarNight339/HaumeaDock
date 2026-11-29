//! Right-click menu for a dock button, shown in its own viewport above the dock
//! (same reason as the tooltip: the dock window is clipped to the capsule).

use eframe::egui::{
    self, Align2, CornerRadius, FontId, Key, Pos2, Rect, Sense, Stroke, StrokeKind,
    ViewportBuilder, ViewportCommand, ViewportId, pos2, vec2,
};

use super::theme;
use crate::core::command::{self, Command};
use crate::core::model::{AppKey, DockItem};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuAction {
    Run(Vec<Command>),
    Pin,
    Unpin,
}

/// One clickable row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuEntry {
    pub label: String,
    pub action: MenuAction,
}

/// Rows for an item: open new, pin/unpin, close.
pub fn entries(item: &DockItem) -> Vec<MenuEntry> {
    let mut out = Vec::new();
    if let Some(cmd) = command::launch(item) {
        let label = if item.windows.is_empty() {
            "เปิด"
        } else {
            "เปิดหน้าต่างใหม่"
        };
        out.push(MenuEntry {
            label: label.into(),
            action: MenuAction::Run(vec![cmd]),
        });
    }
    // Apps we can't relaunch (unknown exe) can't be pinned either.
    if !matches!(item.key, AppKey::Unknown(_)) {
        out.push(if item.pinned {
            MenuEntry {
                label: "เลิกปักหมุด".into(),
                action: MenuAction::Unpin,
            }
        } else {
            MenuEntry {
                label: "ปักหมุด".into(),
                action: MenuAction::Pin,
            }
        });
    }
    match item.windows.len() {
        0 => {}
        1 => out.push(MenuEntry {
            label: "ปิดหน้าต่าง".into(),
            action: MenuAction::Run(command::close_all(item)),
        }),
        n => out.push(MenuEntry {
            label: format!("ปิดทั้งหมด ({n})"),
            action: MenuAction::Run(command::close_all(item)),
        }),
    }
    out
}

/// Open menu state, kept by the app between frames.
#[derive(Debug, Clone)]
pub struct OpenMenu {
    pub key: AppKey,
    pub title: String,
    pub entries: Vec<MenuEntry>,
    /// Screen point (logical): button centre-x, dock top-y.
    pub anchor: Pos2,
    /// Set once the menu window has had focus; losing it afterwards closes the menu.
    pub had_focus: bool,
}

pub enum MenuOutcome {
    Open,
    Closed,
    Chosen(MenuAction),
}

fn font() -> FontId {
    FontId::proportional(theme::MENU_FONT_SIZE)
}

pub fn show(ctx: &egui::Context, menu: &mut OpenMenu) -> MenuOutcome {
    let text_width = |s: &str| {
        ctx.fonts_mut(|f| f.layout_no_wrap(s.to_owned(), font(), theme::TEXT))
            .size()
            .x
    };
    let widest = std::iter::once(menu.title.as_str())
        .chain(menu.entries.iter().map(|e| e.label.as_str()))
        .map(text_width)
        .fold(0.0, f32::max);
    let rows = menu.entries.len() + 1; // + title row
    let size = vec2(
        (widest + 2.0 * (theme::MENU_ITEM_PAD_X + theme::MENU_PAD)).max(theme::MENU_MIN_WIDTH),
        rows as f32 * theme::MENU_ITEM_HEIGHT + 2.0 * theme::MENU_PAD,
    );
    let pos = pos2(
        (menu.anchor.x - size.x / 2.0).round(),
        (menu.anchor.y - theme::TOOLTIP_GAP - size.y).round(),
    );

    let builder = ViewportBuilder::default()
        .with_title("HaumeaDock menu")
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_taskbar(false)
        .with_always_on_top()
        .with_inner_size(size)
        .with_position(pos);

    ctx.show_viewport_immediate(ViewportId::from_hash_of("haumea-menu"), builder, |ui, _| {
        let (focused, escape, close_requested) = ui.input(|i| {
            (
                i.viewport().focused.unwrap_or(false),
                i.key_pressed(Key::Escape),
                i.viewport().close_requested(),
            )
        });
        if focused {
            menu.had_focus = true;
        }
        if escape || close_requested || (menu.had_focus && !focused) {
            if close_requested {
                ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
            }
            return MenuOutcome::Closed;
        }

        let rect = Rect::from_min_size(ui.max_rect().min, size);
        ui.painter().rect(
            rect.shrink(0.5),
            CornerRadius::same(theme::MENU_RADIUS),
            theme::MENU_BG,
            Stroke::new(1.0, theme::MENU_BORDER),
            StrokeKind::Inside,
        );

        let row = |i: usize| {
            Rect::from_min_size(
                rect.min
                    + vec2(
                        theme::MENU_PAD,
                        theme::MENU_PAD + i as f32 * theme::MENU_ITEM_HEIGHT,
                    ),
                vec2(
                    rect.width() - 2.0 * theme::MENU_PAD,
                    theme::MENU_ITEM_HEIGHT,
                ),
            )
        };
        let text_pos = |r: Rect| pos2(r.left() + theme::MENU_ITEM_PAD_X, r.center().y);

        ui.painter().text(
            text_pos(row(0)),
            Align2::LEFT_CENTER,
            &menu.title,
            font(),
            theme::MENU_TEXT_DIM,
        );

        for (i, entry) in menu.entries.iter().enumerate() {
            let r = row(i + 1);
            let response = ui.interact(r, ui.scope_id().with(("menu-row", i)), Sense::click());
            if response.hovered() {
                ui.painter().rect_filled(
                    r,
                    CornerRadius::same(theme::MENU_ITEM_RADIUS),
                    theme::MENU_HOVER,
                );
            }
            ui.painter().text(
                text_pos(r),
                Align2::LEFT_CENTER,
                &entry.label,
                font(),
                theme::TEXT,
            );
            if response.clicked() {
                return MenuOutcome::Chosen(entry.action.clone());
            }
        }
        MenuOutcome::Open
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::WindowId;

    fn item(key: AppKey, windows: &[isize]) -> DockItem {
        DockItem {
            key,
            name: "App".into(),
            pinned: false,
            windows: windows.iter().map(|&w| WindowId(w)).collect(),
            is_active: false,
        }
    }

    fn labels(e: &[MenuEntry]) -> Vec<&str> {
        e.iter().map(|e| e.label.as_str()).collect()
    }

    #[test]
    fn running_unpinned_exe_app() {
        let e = entries(&item(AppKey::Exe(r"c:\a.exe".into()), &[1, 2]));
        assert_eq!(labels(&e), ["เปิดหน้าต่างใหม่", "ปักหมุด", "ปิดทั้งหมด (2)"]);
        assert_eq!(
            e[0].action,
            MenuAction::Run(vec![Command::Launch(r"c:\a.exe".into())])
        );
        assert_eq!(e[1].action, MenuAction::Pin);
        assert!(matches!(&e[2].action, MenuAction::Run(c) if c.len() == 2));
    }

    #[test]
    fn pinned_not_running_store_app() {
        let mut it = item(AppKey::Aumid("x!App".into()), &[]);
        it.pinned = true;
        let e = entries(&it);
        assert_eq!(labels(&e), ["เปิด", "เลิกปักหมุด"]);
        assert_eq!(
            e[0].action,
            MenuAction::Run(vec![Command::LaunchStore("x!App".into())])
        );
    }

    #[test]
    fn unknown_app_can_only_be_closed() {
        let e = entries(&item(AppKey::Unknown(WindowId(1)), &[1]));
        assert_eq!(labels(&e), ["ปิดหน้าต่าง"]);
    }
}

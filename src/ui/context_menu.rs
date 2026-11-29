//! Right-click menu for a dock button, shown in its own viewport above the dock
//! (same reason as the tooltip: the dock window is clipped to the capsule).

use eframe::egui::{
    self, Align2, CornerRadius, FontId, Key, Pos2, Rect, Sense, Stroke, StrokeKind,
    ViewportBuilder, ViewportCommand, ViewportId, pos2, vec2,
};

use super::theme;
use crate::core::command::{self, Command};
use crate::core::model::{AppKey, DockItem};

/// One clickable row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuEntry {
    pub label: String,
    pub commands: Vec<Command>,
}

/// Rows for an item. Pin/unpin joins in phase 5 (needs config saving).
pub fn entries(item: &DockItem) -> Vec<MenuEntry> {
    let mut out = Vec::new();
    if let AppKey::Exe(path) = &item.key {
        out.push(MenuEntry {
            label: "เปิดหน้าต่างใหม่".into(),
            commands: vec![Command::Launch(path.clone())],
        });
    }
    match item.windows.len() {
        0 => {}
        1 => out.push(MenuEntry {
            label: "ปิดหน้าต่าง".into(),
            commands: command::close_all(item),
        }),
        n => out.push(MenuEntry {
            label: format!("ปิดทั้งหมด ({n})"),
            commands: command::close_all(item),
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
    Chosen(Vec<Command>),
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
                return MenuOutcome::Chosen(entry.commands.clone());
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

    #[test]
    fn exe_app_with_windows_gets_launch_and_close_all() {
        let e = entries(&item(AppKey::Exe(r"c:\a.exe".into()), &[1, 2]));
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].commands, vec![Command::Launch(r"c:\a.exe".into())]);
        assert_eq!(e[1].label, "ปิดทั้งหมด (2)");
        assert_eq!(e[1].commands.len(), 2);
    }

    #[test]
    fn store_app_has_no_launch_entry() {
        let e = entries(&item(AppKey::Aumid("x!App".into()), &[1]));
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].label, "ปิดหน้าต่าง");
    }

    #[test]
    fn pinned_not_running_only_launches() {
        let e = entries(&item(AppKey::Exe(r"c:\a.exe".into()), &[]));
        assert_eq!(e.len(), 1);
    }
}
